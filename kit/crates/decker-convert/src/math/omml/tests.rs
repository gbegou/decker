//! Tests of the conversion of Typst math to OMML.

use super::*;

/// Whether a piece of XML is well formed: its tags closed in order, its `&` starting
/// an entity. Enough to catch a tag left open or a character not escaped.
fn well_formed(xml: &str) -> Result<(), String> {
    let mut open: Vec<&str> = vec![];
    let mut rest = xml;
    while let Some(start) = rest.find(['<', '>', '&']) {
        let tail = &rest[start..];
        if tail.starts_with('>') {
            return Err(format!("a `>` outside a tag: {tail}"));
        }
        if tail.starts_with('&') {
            let entity = ["&amp;", "&lt;", "&gt;", "&quot;", "&apos;"].iter().find(|entity| tail.starts_with(**entity));
            let entity = entity.ok_or_else(|| format!("a `&` that starts no entity: {tail}"))?;
            rest = &tail[entity.len()..];
            continue;
        }
        let end = tail.find('>').ok_or("a tag without its end")?;
        let tag = &tail[1..end];
        rest = &tail[end + 1..];
        if let Some(name) = tag.strip_prefix('/') {
            if open.pop() != Some(name) {
                return Err(format!("`</{name}>` closes nothing open"));
            }
        } else if !tag.ends_with('/') {
            open.push(tag.split(' ').next().unwrap_or(tag));
        }
    }
    if !open.is_empty() {
        return Err(format!("left open: {open:?}"));
    }
    Ok(())
}

/// The OMML of a formula without notations, checked to be well formed.
fn omml(source: &str) -> String {
    let none = |_: &str| None;
    let out = to_omml(source, &none).unwrap_or_else(|error| panic!("{source}: {error}"));
    let wrapped = format!("<m:oMath xmlns:m=\"m\">{out}</m:oMath>");
    well_formed(&wrapped).unwrap_or_else(|error| panic!("{source}: {error}\n{out}"));
    out
}

/// A run of text without properties.
fn run(text: &str) -> String {
    format!("<m:r><m:t xml:space=\"preserve\">{text}</m:t></m:r>")
}

#[test]
fn scripts_fractions_and_roots_are_their_elements() {
    assert_eq!(omml("x^2"), format!("<m:sSup><m:e>{}</m:e><m:sup>{}</m:sup></m:sSup>", run("x"), run("2")));
    assert!(omml("a_i^2").starts_with("<m:sSubSup>"));
    assert_eq!(omml("a/b"), format!("<m:f><m:num>{}</m:num><m:den>{}</m:den></m:f>", run("a"), run("b")));
    assert!(omml("sqrt(x)").contains("<m:degHide m:val=\"1\"/>"));
    assert!(omml("root(3, x)").starts_with(&format!("<m:rad><m:deg>{}</m:deg>", run("3"))));
    assert!(omml("binom(n, k)").contains("<m:type m:val=\"noBar\"/>"));
}

#[test]
fn big_operators_take_their_operand() {
    let sum = omml("sum_(i=1)^n i^2");
    assert!(sum.starts_with("<m:nary><m:naryPr><m:chr m:val=\"∑\"/><m:limLoc m:val=\"undOvr\"/>"), "{sum}");
    assert!(sum.ends_with("</m:sSup></m:e></m:nary>"), "{sum}");
    let integral = omml("integral_0^1 f(x) dif x");
    assert!(integral.contains("<m:limLoc m:val=\"subSup\"/>") && integral.ends_with("</m:e></m:nary>"));
    let limit = omml("lim_(x -> 0) f");
    assert!(limit.starts_with("<m:func><m:fName><m:limLow>") && limit.contains("→"), "{limit}");
    assert!(omml("sin(x)").starts_with("<m:func><m:fName><m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr>"));
}

#[test]
fn a_unit_after_a_thin_space_has_that_space_only() {
    let unit = omml("2 thin \"m/s\" thin x");
    assert!(unit.contains(">m/s<"), "{unit}");
    assert!(omml("2 \"m/s\" x").contains("> m/s <"), "the space of the source is kept where it is alone");
}

#[test]
fn delimiters_matrices_and_cases_grow_with_their_content() {
    assert!(
        omml("lr((a/b))").starts_with("<m:d><m:dPr><m:begChr m:val=\"(\"/><m:endChr m:val=\")\"/></m:dPr><m:e><m:f>")
    );
    assert!(omml("abs(x)").contains("<m:begChr m:val=\"|\"/>") && omml("norm(y)").contains("‖"));
    let matrix = omml("mat(1, 2; 3, 4)");
    assert!(matrix.contains("<m:count m:val=\"2\"/>") && matrix.matches("<m:mr>").count() == 2, "{matrix}");
    assert_eq!(omml("vec(a, b)").matches("<m:mr>").count(), 2);
    let cases = omml("cases(1 \"if\" x > 0, 0 \"else\")");
    assert!(cases.contains("<m:begChr m:val=\"{\"/><m:endChr m:val=\"\"/>") && cases.contains("<m:nor/>"), "{cases}");
    assert!(cases.contains("&gt;"));
}

#[test]
fn accents_styles_and_symbols_are_kept() {
    assert!(omml("hat(x)").starts_with("<m:acc><m:accPr><m:chr m:val=\"\u{302}\"/>"));
    assert!(omml("overline(y)").starts_with("<m:bar><m:barPr><m:pos m:val=\"top\"/>"));
    assert!(omml("bold(u)").contains("<m:sty m:val=\"bi\"/>"));
    assert!(omml("upright(d)").contains("<m:sty m:val=\"p\"/>"));
    assert!(omml("bb(R)").contains("<m:scr m:val=\"double-struck\"/>"));
    assert!(omml("cal(L)").contains("<m:scr m:val=\"script\"/>"));
    assert_eq!(omml("alpha <= beta"), format!("{}{}{}", run("α"), run("≤"), run("β")));
    assert!(omml("underbrace(a + b, \"sum\")").starts_with("<m:limLow><m:e><m:groupChr>"));
    assert!(omml("x'").contains("′"));
}

#[test]
fn several_lines_are_an_array_with_its_alignment() {
    let lines = omml("a &= b \\ &= c");
    assert!(lines.starts_with("<m:eqArr><m:e>") && lines.matches("<m:e>").count() == 2, "{lines}");
    assert_eq!(lines.matches("&amp;").count(), 2);
}

#[test]
fn notations_are_expanded() {
    let lookup = |name: &str| match name {
        "velocity" => Some(Definition { arguments: 0, source: "bold(u)".into(), style: None }),
        "dd" => Some(Definition { arguments: 2, source: "(dif #1)/(dif #2)".into(), style: None }),
        _ => None,
    };
    let out = to_omml("velocity + dd(f, x)", &lookup).unwrap();
    assert!(out.contains("<m:sty m:val=\"bi\"/>"), "{out}");
    assert!(out.contains("<m:f><m:num>") && out.contains(&run("f")) && out.contains(&run("x")), "{out}");
    assert!(!out.contains('\u{e000}') && !out.contains("#1"), "{out}");
}

#[test]
fn symbols_are_found_with_their_modifiers_in_any_order() {
    assert_eq!(omml("arrow.r.long"), run("⟶"));
    assert_eq!(omml("arrow.long.r"), run("⟶"));
    assert_eq!(omml("arrow"), run("→"));
    assert_eq!(omml("sym.alpha"), run("α"));
}

#[test]
fn unknown_names_are_all_reported_together() {
    let none = |_: &str| None;
    let error = to_omml("foo + baz(x) + foo", &none).unwrap_err();
    assert_eq!(error, OmmlError::Unknown(vec!["foo".into(), "baz".into()]));
    assert_eq!(error.to_string(), "unknown names, neither Typst's nor notations: foo, baz");
}

#[test]
fn what_word_cannot_show_is_an_error() {
    let none = |_: &str| None;
    assert!(matches!(to_omml("\"unclosed", &none), Err(OmmlError::Invalid(_))));
    let code = to_omml("#x", &none).unwrap_err();
    assert_eq!(code.to_string(), "embedded code (#…) cannot be converted for Word");
    let itself = |name: &str| (name == "loop").then(|| Definition { source: "loop".into(), ..Definition::default() });
    assert_eq!(to_omml("loop", &itself), Err(OmmlError::Recursive("loop".into())));
}

#[test]
fn xml_escapes_its_special_characters() {
    assert_eq!(xml("a < b & c > \"d\""), "a &lt; b &amp; c &gt; &quot;d&quot;");
}
