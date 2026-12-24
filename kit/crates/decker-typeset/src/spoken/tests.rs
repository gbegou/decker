//! What formulas say.

use typst::foundations::Content;
use typst::introspection::Tag;
use typst::layout::{Frame, FrameItem};
use typst::math::EquationElem;

use super::spoken;
use crate::{Engine, Files};

/// The first formula of a frame.
fn formula_in(frame: &Frame) -> Option<Content> {
    frame.items().find_map(|(_, item)| match item {
        FrameItem::Group(group) => formula_in(&group.frame),
        FrameItem::Tag(Tag::Start(element, _)) => element.to_packed::<EquationElem>().map(|found| found.body.clone()),
        _ => None,
    })
}

/// What a formula written in Typst's math says in a language.
fn said(source: &str, language: &str) -> String {
    let compiled = Engine::new().compile(&format!("${source}$"), &Files::default()).unwrap();
    spoken(&formula_in(&compiled.document.pages[0].frame).unwrap(), language)
}

/// Checks what formulas say in English.
fn check(expected: &[(&str, &str)]) {
    for (source, words) in expected {
        assert_eq!(said(source, "en"), *words, "{source}");
    }
}

#[test]
fn a_formula_is_said_in_its_order_with_the_ends_of_long_pieces() {
    check(&[
        ("E = m c^2", "E equals m c squared"),
        ("x^2/2", "fraction x squared, over 2, end fraction"),
        ("a/b", "a over b"),
        ("(a + b)/c", "fraction a plus b, over c, end fraction"),
        ("x_i^n", "x sub i to the power n"),
        ("e^(-k x)", "e to the power minus k x, end power"),
        ("sqrt(x)", "square root of x"),
        ("sqrt(1 + x^2) > 0", "square root of 1 plus x squared, end root is greater than 0"),
        ("root(3, x) root(n, x)", "cube root of x root n of x"),
        ("12.5 \"m/s\"", "12.5 m/s"),
        ("omega <= Omega", "omega is at most capital omega"),
        ("", "empty formula"),
    ]);
}

#[test]
fn sums_limits_and_derivatives_are_said_as_people_say_them() {
    check(&[
        ("sum_(i=1)^n x_i", "sum from i equals 1 to n of x sub i"),
        ("integral_0^1 f(x) dif x", "integral from 0 to 1 of f open parenthesis x close parenthesis d x"),
        ("sum_i x_i", "sum over i of x sub i"),
        ("lim_(x -> 0) x", "limit as x to 0 of x"),
        ("f' + f''", "f prime plus f prime prime"),
        ("(partial u)/(partial t)", "fraction partial u, over partial t, end fraction"),
        ("nabla^2 psi", "nabla squared psi"),
        ("u^* + A^dagger", "u star plus A dagger"),
    ]);
}

#[test]
fn accents_bars_tables_and_braces_are_said() {
    check(&[
        ("hat(x) + arrow(v)", "x hat plus v vector"),
        ("overline(x)", "x bar"),
        ("abs(x) norm(u + v)", "absolute value of x norm of u plus v, end norm"),
        ("mat(1, 0; 0, 1)", "matrix of rows: 1, 0; 0, 1, end matrix"),
        ("vec(a, b)", "vector of a, b, end vector"),
        ("cases(1 \"if\" x > 0, 0)", "cases: 1 if x is greater than 0; 0, end cases"),
        ("binom(n, k)", "n choose k"),
        ("underbrace(a + b, c) = d", "a plus b, c, equals d"),
        ("bold(u) cancel(x)", "u x"),
        // A notation of the document is a formula of its own.
        ("#($theta_0$)^2 / 16", "fraction theta sub 0 squared, over 16, end fraction"),
    ]);
}

#[test]
fn each_language_has_its_words_and_another_has_the_signs() {
    let formula = "integral_0^1 alpha/2 + sqrt(x^2)";
    for (language, words) in [
        ("en", "integral from 0 to 1 of alpha over 2 plus square root of x squared, end root"),
        ("fr", "intégrale de 0 à 1 de alpha sur 2 plus racine carrée de x au carré, fin de racine"),
        ("de", "Integral von 0 bis 1 von Alpha durch 2 plus Wurzel aus x hoch 2, Ende Wurzel"),
        ("es", "integral desde 0 hasta 1 de alfa entre 2 más raíz cuadrada de x al cuadrado, fin de raíz"),
        ("cs", "∫_0^1 α/2 + √x²"),
    ] {
        assert_eq!(said(formula, language), words, "{language}");
    }
}
