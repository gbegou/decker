//! The texts written by this crate are, byte for byte, those the first decker wrote.
//!
//! The files of `tests/golden/` were written by the first decker (before all of it was written
//! again in `kit/`; only git's history has it) from the two notation files next to them: `example.toml`, which is the documented example
//! (`examples/notations.toml`), and `prefixed.toml`, which has names with a prefix. A
//! document made with it relies on these texts: a difference here is a change
//! of behavior, to be made on purpose or not at all.
//!
//! One change was made on purpose: the Typst modules (`*.typ`) now let a symbol or an
//! acronym that differs between languages follow the language of the passage where it is
//! printed (`notation-in-language`), so they were written again by
//! `regenerate_the_goldens`. The module of all definitions is also named
//! `notations-one-word.typ` where it was `notations-defs.typ`, a name a prefix could take. The
//! TOML files are still the first decker's.
//!
//! Another was made on purpose too: the lists print their entries as the notation file has them, where the
//! first decker sorted them by their names, which nobody sees. The LaTeX files were written again for it.

use decker_science::notations::{LatexTarget, NotationSet};

/// The documented example.
const EXAMPLE: &str = include_str!("golden/example.toml");
/// A file whose names have prefixes.
const PREFIXED: &str = include_str!("golden/prefixed.toml");

/// Reads one of the two notation files.
fn read(text: &str) -> NotationSet {
    NotationSet::from_toml(text).expect("the notation files of the tests are valid")
}

#[test]
fn the_example_is_written_back_as_the_old_code_wrote_it() {
    assert_eq!(read(EXAMPLE).to_toml(), include_str!("golden/example.written.toml"));
    assert_eq!(read(PREFIXED).to_toml(), include_str!("golden/prefixed.written.toml"));
}

#[test]
fn a_file_the_old_code_wrote_is_read_and_written_the_same() {
    for written in [include_str!("golden/example.written.toml"), include_str!("golden/prefixed.written.toml")] {
        assert_eq!(read(written).to_toml(), written);
    }
    assert_eq!(read(include_str!("golden/example.written.toml")), read(EXAMPLE));
}

#[test]
#[ignore = "writes the golden files again: run it after a deliberate change"]
fn regenerate_the_goldens() {
    let golden = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let set = read(EXAMPLE);
    std::fs::write(golden.join("example.en.typ"), set.to_typst("en")).expect("written");
    std::fs::write(golden.join("example.fr.typ"), set.to_typst("fr")).expect("written");
    let latex = |set: &NotationSet, language: &str, target, definition: &str| {
        set.to_latex(language, target, definition, &|_| None).expect("the examples have few groups")
    };
    let nomencl = latex(&set, "fr", LatexTarget::NomenclAcro, "");
    std::fs::write(golden.join("example.fr.nomencl.tex"), nomencl).expect("written");
    let glossaries = latex(&set, "en", LatexTarget::Glossaries, "providecommand");
    std::fs::write(golden.join("example.en.glossaries.tex"), glossaries).expect("written");
    let prefixed = latex(&read(PREFIXED), "", LatexTarget::NomenclAcro, "");
    std::fs::write(golden.join("prefixed.nomencl.tex"), prefixed).expect("written");
    for (name, text) in read(PREFIXED).to_typst_files("") {
        std::fs::write(golden.join(format!("prefixed.{name}")), text).expect("written");
    }
}

#[test]
fn the_typst_module_is_the_one_the_old_code_wrote() {
    let set = read(EXAMPLE);
    assert_eq!(set.to_typst("en"), include_str!("golden/example.en.typ"));
    assert_eq!(set.to_typst("fr"), include_str!("golden/example.fr.typ"));
    // Without prefixes there is one file, and it is the module.
    assert_eq!(set.to_typst_files("fr"), [("notations.typ".to_string(), set.to_typst("fr"))]);
}

#[test]
fn the_typst_files_of_prefixed_names_are_those_the_old_code_wrote() {
    let files = read(PREFIXED).to_typst_files("");
    let expected = [
        ("notations.typ", include_str!("golden/prefixed.notations.typ")),
        ("notations-one-word.typ", include_str!("golden/prefixed.notations-one-word.typ")),
        ("notations-blq.typ", include_str!("golden/prefixed.notations-blq.typ")),
        ("notations-jet.typ", include_str!("golden/prefixed.notations-jet.typ")),
    ];
    assert_eq!(files.len(), expected.len());
    for ((name, text), (expected_name, expected_text)) in files.iter().zip(expected) {
        assert_eq!(name, expected_name);
        assert_eq!(text, expected_text, "{name}");
    }
}

#[test]
fn the_latex_file_is_the_one_the_old_code_wrote() {
    let set = read(EXAMPLE);
    let nomencl = set.to_latex("fr", LatexTarget::NomenclAcro, "", &|_| None).expect("the example has few groups");
    assert_eq!(nomencl, include_str!("golden/example.fr.nomencl.tex"));
    let glossaries =
        set.to_latex("en", LatexTarget::Glossaries, "providecommand", &|_| None).expect("glossaries has no limit");
    assert_eq!(glossaries, include_str!("golden/example.en.glossaries.tex"));
    let prefixed = read(PREFIXED).to_latex("", LatexTarget::NomenclAcro, "", &|_| None).expect("the file has no group");
    assert_eq!(prefixed, include_str!("golden/prefixed.nomencl.tex"));
}

/// Strings are written the way the first decker wrote them. It chose a literal string (single
/// quotes) when that avoids doubling backslashes, and left the others to the `toml` crate,
/// which has its own preferences: three quotes around a text that holds a quote or a line
/// break. The expected texts below were printed by it.
#[test]
fn awkward_strings_are_quoted_as_the_old_code_quoted_them() {
    let cases = [
        ("u", r#""u""#),
        (r"\delta", r"'\delta'"),
        (r#"italic("Re")"#, r#"'italic("Re")'"#),
        ("it's", r#""it's""#),
        (r"it's \x", r"'''it's \x'''"),
        (r#"it's "q""#, r#""""it's "q"""""#),
        ("line\nbreak", "\"\"\"\nline\nbreak\"\"\""),
        ("tab\there", r#""tab\there""#),
        ("é ü", r#""é ü""#),
        ("'''", r#""'''""#),
    ];
    for (symbol, written) in cases {
        let mut set = NotationSet::default();
        set.notations.push(decker_science::notations::Notation {
            name: "aa".into(),
            symbol: decker_science::notations::Translated::single(
                "en",
                decker_science::notations::Rendered::both(symbol),
            ),
            ..Default::default()
        });
        let text = set.to_toml();
        assert!(text.ends_with(&format!("symbol = {written}\n")), "{symbol:?} is written {text}");
        assert_eq!(read(&text), set);
    }
}

#[test]
fn nomencl_refuses_more_groups_than_it_has_letters() {
    let mut text = String::new();
    for letter in 'a'..='z' {
        text.push_str(&format!(
            "[groups.g{letter}]\ntitle = 'G'\n[notations.n{letter}]\ngroup = 'g{letter}'\nsymbol = 'x'\n"
        ));
    }
    let set = read(&text);
    let error = set.to_latex("", LatexTarget::NomenclAcro, "", &|_| None).expect_err("26 groups are one too many");
    assert_eq!(error.to_string(), "26 groups have notations: nomencl tells at most 25 apart (use glossaries)");
    assert!(set.to_latex("", LatexTarget::Glossaries, "", &|_| None).is_ok());
}
