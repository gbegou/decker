//! The tests of the conversion from LaTeX: formulas and the Typst expected of them (those
//! of the former importer among them), what is reported, the display and numbering of a
//! formula, and checks that every result is Typst that Typst parses and that the
//! conversion back to LaTeX accepts.

use super::symbols::{symbol, OPERATORS, PREFERRED, SPACES};
use super::{math_to_typst, nodes_to_typst, to_typst, APPROXIMATED, REFERENCE, UNKNOWN_COMMAND, UNKNOWN_ENVIRONMENT};
use crate::math::latex::{to_latex, SYMBOLS};

/// Formulas: LaTeX, then the Typst expected.
const CASES: &[(&str, &str)] = &[
    // Those of the former importer's tests.
    (
        r"\frac{\partial u}{\partial t} + u\cdot\nabla u = -\frac{1}{\rho}\nabla p",
        "(partial u)/(partial t) + u dot.op nabla u = - 1/rho nabla p",
    ),
    (r"E = mc^2", "E = m c^2"),
    (r"x = 1", "x = 1"),
    (
        r"u = \begin{cases} 1 & x > 0, \\ 0 & \text{otherwise} \end{cases} \quad M = \begin{pmatrix} a & b \\ c & d \end{pmatrix}",
        "u = cases(1 & x > 0\",\", 0 & \"otherwise\") quad M = mat(a, b; c, d)",
    ),
    (r"a^2", "a^2"),
    (r"\bm{u}", "bold(u)"),
    (r"T=\{\alpha:\mbox{$\alpha$ is valid}\}", "T = {alpha : alpha \" is valid\"}"),
    (r"q\in(0,1]", "q in \\(0, 1\\]"),
    (r"\frac12\hat S", "1/2 hat(S)"),
    (r"\textbf{y}\in{\cal R}", "upright(bold(y)) in cal(R)"),
    (r"\check\theta\circ g", "caron(theta) compose g"),
    (r"{n \choose k}", "binom(n, k)"),
    (r"\mathop{\rm sup}_x\big(x\big)", "sup_x (x)"),
    (r"x \gg 1", "x >> 1"),
    (r"A\,m\,s^{-1}", "A thin m thin s^(- 1)"),
    (r"^{-1}", "\"\"^(- 1)"),
    (r"\mathit{Re} = 10^4 \in \mathbb{R}^3", "italic(\"Re\") = 10^4 in RR^3"),
    // Arguments not in braces, plain TeX, operators made of commands.
    (r"{\mathcal R} + \mathbb E x", "cal(R) + EE x"),
    (r"\mathbf \alpha \cdot \bm{u}", "upright(bold(alpha)) dot.op bold(u)"),
    (r"\operatorname*{\arg\!\min}", "op(\"arg min\", limits: #true)"),
    (r"\textbf{y} = {\cal R} + \bf{\dot{y}}", "upright(bold(y)) = cal(R) + upright(bold(dot(y)))"),
    (r"\frac12 + \hat S + \sqrt[3]2", "1/2 + hat(S) + root(3, 2)"),
    (r"\sin\!x =~ \big\{ a \Big)", "sin x = space.nobreak \\{a\\)"),
    (r"{n \choose k} + {1 \over 2}", "binom(n, k) + 1/2"),
    (r"\tiny\pm 1", "plus.minus 1"),
    (r"x_{\rm th} + y", "x_upright(\"th\") + y"),
    (r"f''(x) \varpropto \mathds{1}", "f''(x) prop bb(1)"),
    (r"\check\theta \stackrel{d}{=} \mathop{\rm sup}", "caron(theta) limits(=)^d sup"),
    (r"{\rm{ }}a {\rm{d}}x", "a upright(d) x"),
    (r"\frac1{{\hat s}}", "1/hat(s)"),
    (r"\mbox{if $x>0$ and}", "\"if \" x > 0 \" and\""),
    (r"\textbf{max} {\bf x} \textrm{s}", "upright(bold(\"max\")) upright(bold(x)) \"s\""),
    // Packages: physics, braket, nicefrac, siunitx.
    (r"\xrightarrow{d} \comm{A}{B}", "limits(arrow.r.long)^d lr([A, B])"),
    (r"\SI{3}{\meter\per\second} \unit{km}", "3 thin \"m/s\" \"km\""),
    (r"\ket{\psi}", "lr(bar.v psi chevron.r)"),
    (r"\braket{a}{b} = \braket{a|b}", "lr(chevron.l a mid(|) b chevron.r) = lr(chevron.l a mid(|) b chevron.r)"),
    (r"\qty(\ket{x}) \nicefrac{1}{2}", "(lr(bar.v x chevron.r)) 1 slash 2"),
    (r"\abs{x} + \norm{v}", "abs(x) + norm(v)"),
    // Fractions, roots, scripts and their grouping.
    (r"\dfrac{a}{b} + \tfrac{1}{x+1}", "a/b + 1/(x + 1)"),
    (r"\frac{a}{b}^2", "frac(a, b)^2"),
    (r"\frac{(a+b)}{2}", "((a + b))/2"),
    (r"\frac{f(x)}{2}", "(f(x))/2"),
    (r"\frac{x^2}{y_i}", "x^2/y_i"),
    (r"\sqrt{x+1} + \sqrt{\frac{a}{b}}", "sqrt(x + 1) + sqrt(a/b)"),
    (r"x^{2n}_{i+1} + x'", "x^(2n)_(i + 1) + x'"),
    (r"a_{b_c} + e^{-x^2}", "a_(b_c) + e^(- x^2)"),
    (r"x^\alpha + x^{\alpha} + x_\mathrm{max}", "x^alpha + x^alpha + x_upright(\"max\")"),
    (r"{}^{14}C", "\"\"^14 C"),
    (r"(a+b)^2 [x]_i (y)", "(a + b)^2 [x]_i (y)"),
    (r"(0,1]^2 f(x)^{-1}(y)", "\\(0, 1\\]^2 f(x)^(- 1) (y)"),
    (r"|x|^2 + ||y|| \to |-z|", "|x|^2 + ||y|| -> |- z|"),
    (r"\comm*{a}{b} \AA \ketbra{a}", "lr([a, b]) angstrom lr(bar.v a chevron.r) lr(chevron.l a bar.v)"),
    (r"\mbox{\ensuremath{\bullet} for \alpha} \textsf{A-B}", "bullet \" for \" alpha sans(\"A-B\")"),
    (r"{a+b}^2", "attach(a + b)^2"),
    (r"10^{-3} \times 2.5", "10^(- 3) times 2.5"),
    (r"x^{1.5} + x^{\frac{1}{2}}", "x^1.5 + x^(1/2)"),
    (r"2x + 3\alpha", "2x + 3 alpha"),
    // Operators and limits.
    (r"\sum_{i=1}^{n} i = \frac{n(n+1)}{2}", "sum_(i = 1)^n i = (n(n + 1))/2"),
    (r"\int\limits_0^\infty e^{-x^2}\,dx", "limits(integral)_0^infinity e^(- x^2) thin d x"),
    (r"\sum\nolimits_i a_i", "scripts(sum)_i a_i"),
    (r"\lim_{x \to 0} \frac{\sin x}{x} = 1", "lim_(x -> 0) (sin x)/x = 1"),
    (r"\sin(x) + \log_2 n", "sin (x) + log_2 n"),
    (r"\operatorname{Re} z + \det A + \operatorname{sin} x", "op(\"Re\") z + det A + sin x"),
    (r"a \bmod n = a \pmod{n}", "a mod n = a (mod n)"),
    // Symbols.
    (r"\alpha\beta\gamma \Gamma \varepsilon \epsilon \varphi", "alpha beta gamma Gamma epsilon epsilon.alt phi"),
    (r"a \le b \leq c \ne d \geq e", "a <= b <= c != d >= e"),
    (r"a \to b \Rightarrow c \iff d \mapsto e", "a -> b => c <==> d |-> e"),
    (r"\infty \partial \nabla \hbar \ell", "infinity partial nabla planck ell"),
    (r"x \in A \cup B \subseteq C", "x in A union B subset.eq C"),
    (r"\forall x \exists y: x \neq y", "forall x exists y : x != y"),
    (r"a \cdots b \ldots c \dots d", "a dots.h.c b dots.h c dots.h d"),
    (r"\not= \not\in \not\subset \not\leq", "eq.not in.not subset.not cancel(<=)"),
    (r"50\% \# \$ \& \_ a/b", "50 percent hash dollar amp \\_ a slash b"),
    (r"n! + (a, b; c)", "n! + (a, b; c)"),
    (r"A^\top + \bot + \mid", "A^top + bot + divides"),
    (r"\langle a, b \rangle \lvert x \rvert \| v \|", "chevron.l a, b chevron.r|x| ||v||"),
    // Spaces.
    (r"a\,b\:c\;d\quad e\qquad f\ g\!h", "a thin b med c thick d quad e wide f space g h"),
    // Accents and fonts.
    (
        r"\vec{v} \cdot \dot{x} \ddot{y} \bar{z} \tilde{w} \widehat{xy}",
        "arrow(v) dot.op dot(x) dot.double(y) macron(z) tilde(w) hat(x y)",
    ),
    (r"\breve a \acute b \grave c \mathring d \overline{x+y}", "breve(a) acute(b) grave(c) circle(d) overline(x + y)"),
    (r"\mathcal{L} \mathfrak{g} \mathsf{A} \mathtt{x} \mathscr{F}", "cal(L) frak(g) sans(A) mono(x) scr(F)"),
    (r"\mathrm{d}x + \mathrm{max} + \mathit{Re}", "upright(d) x + upright(\"max\") + italic(\"Re\")"),
    (r"\text{for all } x", "\"for all \" x"),
    (r"\text{a ``b'' \% c}", "\"a ``b'' % c\""),
    // Delimiters.
    (r"\left( \frac{a}{b} \right)^2", "lr((a/b))^2"),
    (r"\left\{ x \middle| x > 0 \right\}", "lr({x mid(|) x > 0})"),
    (r"\left. \frac{df}{dx} \right|_{x=0}", "lr((d f)/(d x) bar.v)_(x = 0)"),
    (r"\left\langle a, b \right\rangle", "lr(chevron.l a\",\" b chevron.r)"),
    (r"\left\lVert x \right\rVert + \left[ 0, 1 \right)", "lr(||x||) + lr(bracket.l 0\",\" 1 paren.r)"),
    (r"\left( a \left[ b \right] \right)", "lr((a lr([b])))"),
    (r"\bigl( x \bigr) \Big| y", "(x)|y"),
    (r"\left( x", "\\(x"),
    // Environments.
    (r"\begin{bmatrix} 1 & 0 \\ 0 & 1 \end{bmatrix}", "mat(delim: \"[\", 1, 0; 0, 1)"),
    (r"\begin{vmatrix} a & b \\ c & d \end{vmatrix}", "mat(delim: \"|\", a, b; c, d)"),
    (r"\begin{Vmatrix} a \end{Vmatrix} \begin{Bmatrix} a \end{Bmatrix}", "mat(delim: \"||\", a) mat(delim: \"{\", a)"),
    (r"\begin{matrix} a & \\ & d \\ \end{matrix}", "mat(delim: #none, a, \"\"; \"\", d)"),
    (r"\begin{array}{cc} a & b \\ c & d \end{array}", "mat(delim: #none, a, b; c, d)"),
    (r"\begin{pmatrix} f(a, b) & c \end{pmatrix}", "mat(f(a, b), c)"),
    (
        r"f(x) = \left\{ \begin{array}{ll} 1 & x > 0 \\ 0 & \text{else} \end{array} \right.",
        "f(x) = lr(brace.l mat(delim: #none, 1, x > 0; 0, \"else\"))",
    ),
    (r"\begin{dcases} a & b \end{dcases}", "cases(a & b)"),
    (r"\begin{aligned}[t] a &= b \\ &= c \end{aligned}", "a & = b \\\n& = c"),
    (r"\begin{gathered} a \\ b \end{gathered}", "a \\\nb"),
    (r"\sum_{\substack{i < n \\ j < m}} a_{ij}", "sum_(i < n \\ j < m) a_(i j)"),
    // Braces, stacks, cancellations, classes.
    (
        r"\overbrace{a + b}^{n} + \underbrace{x}_{y} + \overbrace{z}",
        "overbrace(a + b, n) + underbrace(x, y) + overbrace(z)",
    ),
    (r"\underset{x \to 0}{\lim} \overset{!}{=}", "limits(lim)_(x -> 0) limits(=)^!"),
    (r"\xleftarrow[a]{b}", "limits(arrow.l.long)_a^b"),
    (r"\cancel{x} \bcancel{y} \xcancel{z}", "cancel(x) cancel(y, inverted: #true) cancel(z, cross: #true)"),
    (r"a \mathrel{R} b \mathbin{\star} c", "a class(\"relation\", R) b class(\"binary\", star.op) c"),
    // What is left out or kept as it is.
    (r"\displaystyle\sum_i x_i \hspace{1em} \color{red} y", "sum_i x_i y"),
    (r"\ensuremath{x} \textcolor{red}{y}", "x y"),
];

/// Formulas whose Typst is checked for validity only: the property tests run on them
/// and on [`CASES`].
const MORE: &[&str] = &[
    r"\int_{-\infty}^{\infty} e^{-\frac{x^2}{2\sigma^2}} \, dx = \sigma\sqrt{2\pi}",
    r"\nabla \times \mathbf{E} = -\frac{\partial \mathbf{B}}{\partial t}",
    r"\mathcal{F}\{f\}(\xi) = \int f(x) e^{-2\pi i x \xi}\,dx",
    r"\left[ -\frac{\hbar^2}{2m}\nabla^2 + V(\mathbf{r}) \right] \psi = E\psi",
    r"\det\begin{pmatrix} a & b \\ c & d \end{pmatrix} = ad - bc",
    r"P(A \mid B) = \frac{P(B \mid A) P(A)}{P(B)}",
    r"\binom{n}{k} = \frac{n!}{k!(n-k)!}",
    r"f(x) = \begin{cases} x^2 & \text{if } x \geq 0 \\ -x & \text{otherwise} \end{cases}",
    r"\| x \|_2 = \sqrt{\sum_i |x_i|^2}",
    r"\overline{z} \cdot \underline{w} \widetilde{abc}",
    r"\lfloor x \rfloor + \lceil y \rceil",
    r"x \in [0, 1), y \in (0, 1], z \in ]0, 1[",
    r"\{ x \in \mathbb{R} : x > 0 \}",
    r"\sum_{i=1}^{\infty} \frac{1}{i^2} = \frac{\pi^2}{6}",
    r"\prod_{k} \left( 1 - \frac{1}{p_k^s} \right)^{-1}",
    r"A^\top A^{-1} A^\dagger A^* A'",
    r"\dot{x}' = \ddot{y}_{i}^{2}",
    r"\frac{1}{1 + \frac{1}{1 + \frac{1}{x}}}",
    r"\sqrt[n]{\frac{a}{b}}",
    r"\left| \frac{a}{b} \right| \left\| \frac{a}{b} \right\|",
    r"a \pm b \mp c \times d \div e",
    r"\alpha_{\beta_{\gamma_\delta}}",
    r"\text{if } \$5 \text{ then}",
    r"\frac{}{} + \sqrt{} + x^{}",
    r"\left( \begin{array}{c} n \\ k \end{array} \right)",
    r"a \\ b & c",
    r"\begin{split} a &= b \\ c \end{split} \tag{1}",
    r"\label{x} x \eqref{y}",
    r"\boxed{E = mc^2} \phantom{x}",
    r"\unknown \alsounknown{a}{b} \begin{weird} x & y \end{weird}",
    r"\frac{a",
    r"x^",
    r"\left( \right.",
    r"( ( ( x",
    r") ) ] }",
];

/// Whether the Typst parses as math without errors; the errors otherwise.
fn parses(typst: &str) -> Result<(), String> {
    let root = typst_syntax::parse_math(typst);
    match root.errors().first() {
        None => Ok(()),
        Some(error) => Err(error.message.to_string()),
    }
}

#[test]
fn formulas_convert_to_the_expected_typst() {
    let mut wrong = Vec::new();
    for (latex, expected) in CASES {
        let typst = to_typst(latex).typst;
        if typst != *expected {
            wrong.push(format!("{latex}\n  expected {expected:?}\n  got      {typst:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_result_is_typst_that_parses() {
    let all = CASES.iter().map(|(latex, _)| *latex).chain(MORE.iter().copied());
    for latex in all {
        let typst = to_typst(latex).typst;
        assert_eq!(parses(&typst), Ok(()), "{latex} gave {typst:?}");
    }
}

#[test]
fn every_result_goes_back_to_latex() {
    // The conversion back accepts only Typst that is valid and whose names are known.
    // A formula with an unknown command is written with texts, which it accepts too.
    let all = CASES.iter().map(|(latex, _)| *latex).chain(MORE.iter().copied());
    for latex in all {
        let typst = to_typst(latex).typst;
        assert!(to_latex(&typst).is_ok(), "{latex} gave {typst:?}: {:?}", to_latex(&typst));
    }
}

#[test]
fn a_symbol_goes_to_typst_and_back_unchanged() {
    for (name, tex) in SYMBOLS {
        let Some(command) = tex.strip_prefix('\\') else { continue };
        let one = command.chars().all(|c| c.is_ascii_alphabetic()) || command.chars().count() == 1;
        if !one || symbol(command).is_none() {
            continue;
        }
        let typst = to_typst(tex).typst;
        let back = to_latex(&typst).unwrap_or_else(|error| panic!("{tex} gave {typst:?}: {error}"));
        let expected = to_latex(name).unwrap_or_default();
        assert_eq!(back, expected, "{tex} gave {typst:?}");
    }
}

#[test]
fn every_name_of_the_tables_is_known_to_typst() {
    let preferred = PREFERRED.iter().map(|(_, typst)| *typst);
    let spaces = SPACES.iter().map(|(_, typst)| *typst).filter(|typst| !typst.is_empty());
    for typst in preferred.chain(spaces).chain(OPERATORS.iter().copied()) {
        assert!(to_latex(typst).is_ok(), "{typst}: {:?}", to_latex(typst));
    }
    for operator in OPERATORS {
        // The operators keep their name both ways.
        assert_eq!(to_latex(operator).ok(), Some(format!("\\{operator}")), "{operator}");
    }
}

#[test]
fn an_unknown_command_is_shown_and_reported_with_its_name() {
    let source = r"a \unknowncommandzz{b} + \foo";
    let converted = to_typst(source);
    assert_eq!(converted.typst, "a \"\\\\unknowncommandzz{\" b \"}\" + \"\\\\foo\"");
    let names: Vec<_> = converted.problems.iter().map(|problem| (problem.code, problem.name.as_deref())).collect();
    assert_eq!(names, [(UNKNOWN_COMMAND, Some("unknowncommandzz")), (UNKNOWN_COMMAND, Some("foo"))]);
    assert_eq!(converted.problems[0].span.slice(source), r"\unknowncommandzz");
}

#[test]
fn what_is_converted_roughly_is_reported() {
    let converted = to_typst(r"\boxed{x} \eqref{eq:a} \begin{weird} y \end{weird} \begin{rcases} a \end{rcases}");
    let codes: Vec<_> = converted.problems.iter().map(|problem| problem.code).collect();
    assert_eq!(codes, [APPROXIMATED, REFERENCE, UNKNOWN_ENVIRONMENT, APPROXIMATED]);
    assert_eq!(converted.typst, "x \"eq:a\" \"\\\\begin{weird}\" y \"\\\\end{weird}\" cases(a)");
}

#[test]
fn the_problems_of_reading_come_with_their_code() {
    let converted = to_typst(r"\frac{a");
    assert_eq!(converted.problems[0].code, "tex.unclosed-group");
    assert_eq!(parses(&converted.typst), Ok(()));
}

#[test]
fn an_empty_formula_is_empty() {
    assert_eq!(to_typst("").typst, "");
    assert_eq!(to_typst("  ").typst, "");
}

#[test]
fn a_display_environment_says_how_it_is_numbered() {
    let converted = to_typst(r"\begin{align} a &= b + c, \label{eq:a}\\ d &= e \nonumber \end{align}");
    assert_eq!(converted.typst, "a & = b + c, \\\nd & = e");
    assert!(converted.display && converted.numbered && converted.multiline);
    assert_eq!(converted.labels, ["eq:a"]);

    let converted = to_typst(r"\begin{equation} x \nonumber \end{equation}");
    assert!(converted.display && !converted.numbered && !converted.multiline);

    let converted = to_typst(r"\begin{gather*} a \\ b \end{gather*}");
    assert!(converted.display && !converted.numbered && converted.multiline);

    let converted = to_typst(r"\[ x \tag{A} \]");
    assert!(converted.display && converted.numbered);
    assert_eq!(converted.tag.as_deref(), Some("A"));

    let converted = to_typst(r"\begin{equation}\begin{split} a &= b \\ &= c \end{split}\end{equation}");
    assert_eq!(converted.typst, "a & = b \\\n& = c");
    assert!(converted.numbered && converted.multiline);

    let converted = to_typst("x + y");
    assert!(!converted.display && !converted.numbered && !converted.multiline);
}

#[test]
fn the_formulas_of_a_document_convert_from_their_nodes() {
    let parsed = decker_tex::read(r"Let $x^2$ and \begin{equation*} \alpha \end{equation*}");
    let formulas: Vec<_> = parsed.nodes.iter().filter_map(|node| node.as_math()).collect();
    assert_eq!(nodes_to_typst(&formulas[0].body).typst, "x^2");
    let displayed = math_to_typst(formulas[1]);
    assert_eq!(displayed.typst, "alpha");
    assert!(displayed.display && !displayed.numbered);
}

#[test]
fn a_label_keeps_the_underscores_a_formula_reads_as_scripts() {
    let converted = to_typst(r"\begin{equation} x \label{eq_one^a} \end{equation}");
    assert_eq!(converted.labels, ["eq_one^a"]);
}
