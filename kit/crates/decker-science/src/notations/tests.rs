//! Tests of the notation files: read, checked, changed, written, and the Typst and LaTeX made of
//! them. The expected texts date from the first decker, whose documents rely on them: a
//! difference is a change of behavior, to be made on purpose or not at all.

use super::*;

/// A file with one of everything.
const EXAMPLE: &str = r#"
version = 1
languages = ["en", "fr"]

[styles.vect]
template = { latex = '\boldsymbol{#1}', typst = 'bold(#1)' }

[groups.symbols]
title = { en = "Symbols", fr = "Symboles" }

[groups.symbols.greek]
title = { en = "Greek letters", fr = "Lettres grecques" }

[notations.velocity]
group = "symbols"
style = "vect"
symbol = 'u'
description = { en = "Velocity", fr = "Vitesse" }
units = { latex = '\si{\metre\per\second}', typst = 'm/s' }

[notations.redelta]
group = "symbols"
sort = "re delta"
symbol = { latex = '\mathit{Re}_{@{blthickness}}', typst = 'italic("Re")_(@{blthickness})' }
description = "Reynolds number based on @{blthickness}"

[notations.blthickness]
group = "symbols.greek"
symbol = { latex = '\delta', typst = 'delta' }
description = { en = "Boundary-layer thickness", fr = "Épaisseur de couche limite" }

[notations.norm]
arguments = 1
symbol = { latex = '\left\lVert #1 \right\rVert', typst = 'lr(|| #1 ||)' }

[acronyms.cfd]
keywords = ["numerics"]
short = { en = "CFD", fr = "MFN" }
long = { en = "computational fluid dynamics", fr = "mécanique des fluides numérique" }

[abbreviations.wrt]
short = "w.r.t."
long = "with respect to"
"#;

/// The file of the documentation (`examples/notations.toml` at the root of the
/// repository), copied next to the tests.
const DOCUMENTED: &str = include_str!("../../tests/golden/example.toml");

/// A file with names that have a prefix.
const PREFIXED: &str = "[styles.vect]\ntemplate = 'bold(#1)'\n[notations.speed]\nstyle = 'vect'\nsymbol = 'u'\n[notations.blq.thickness]\nsymbol = { latex = '\\delta', typst = 'delta' }\ndescription = 'Thickness'\n[notations.blq.re]\narguments = 1\nsymbol = 'R_(#1)'\n[notations.jet.thickness]\nsymbol = 'b'\n[notations.ratio]\nsymbol = '@{blq.thickness} / @{jet.thickness} + @{blq.re}(x)'\n[acronyms.blq.bl]\nshort = 'BL'\nlong = 'boundary layer'\n";

/// The file of the LaTeX tests.
const FOR_LATEX: &str = r#"languages = ["en", "fr"]
[styles.vect]
template = { latex = '\boldsymbol{#1}', typst = 'bold(#1)' }
[groups.symbols]
title = { en = "Symbols", fr = "Symboles" }
[groups.symbols.greek]
title = { en = "Greek letters", fr = "Lettres grecques" }
[groups.acronyms]
title = "Acronyms"
[notations.velocity]
group = "symbols"
style = "vect"
symbol = 'u'
description = { en = "Velocity", fr = "Vitesse" }
units = { latex = '\si{\metre\per\second}', typst = 'm/s' }
[notations.redelta]
sort = "re delta"
symbol = { latex = '\mathit{Re}_{@{blthickness}}', typst = 'italic("Re")_(@{blthickness})' }
description = "Reynolds number based on @{blthickness}, in @{cfd}"
[notations.blthickness]
group = "symbols.greek"
symbol = { latex = '\delta', typst = 'delta' }
description = "Boundary-layer thickness"
[notations.norm]
arguments = 1
symbol = { latex = '\left\lVert #1 \right\rVert', typst = 'lr(|| #1 ||)' }
[acronyms.cfd]
group = "acronyms"
short = { en = "CFD", fr = "MFN" }
long = { en = "computational fluid dynamics", fr = "mécanique des fluides numérique" }
[abbreviations.wrt]
short = "w.r.t."
long = "with respect to"
"#;

/// The set of the editing tests.
fn set() -> NotationSet {
    NotationSet::from_toml(
        "languages = ['en', 'fr']\n[styles.vect]\ntemplate = 'bold(#1)'\n[groups.sym]\ntitle = 'Symbols'\n[groups.sym.greek]\ntitle = 'Greek'\n[notations.delta]\ngroup = 'sym.greek'\nsymbol = 'delta'\n[notations.re]\nstyle = 'vect'\nsymbol = 'R_(@{delta})'\ndescription = { en = 'Based on @{delta}', fr = 'Basé sur @{delta}' }\n[acronyms.cfd]\nshort = 'CFD'\nlong = 'computational fluid dynamics'\n",
    )
    .expect("the file of the editing tests is valid")
}

#[test]
fn a_file_reads_and_writes_back() {
    let set = NotationSet::from_toml(EXAMPLE).unwrap();
    assert_eq!(set.languages, ["en", "fr"]);
    assert_eq!(set.groups.iter().map(|g| g.key.as_str()).collect::<Vec<_>>(), ["symbols", "symbols.greek"]);
    assert_eq!(set.notations[0].symbol, Translated::single("en", Rendered::both("u")));
    assert_eq!(
        set.notations[1].description.0,
        [("en".to_string(), Rendered::both("Reynolds number based on @{blthickness}"))]
    );
    assert_eq!(set.acronym_names(), ["cfd", "wrt"]);
    assert!(set.acronyms[1].abbreviation && !set.acronyms[0].abbreviation);
    let written = set.to_toml();
    assert_eq!(NotationSet::from_toml(&written).unwrap(), set, "{written}");
    assert!(
        written.contains("[styles.vect]\ntemplate = { latex = '\\boldsymbol{#1}', typst = \"bold(#1)\" }\n"),
        "{written}"
    );
    assert!(written.contains("[groups.symbols.greek]\ntitle = { en = \"Greek letters\", fr = \"Lettres grecques\" }\n"));
    assert!(written.contains("[abbreviations.wrt]\nshort = \"w.r.t.\"\n"));
}

/// The file of the documentation is a valid file, written back the same.
#[test]
fn the_example_file_is_valid() {
    let set = NotationSet::from_toml(DOCUMENTED).unwrap();
    assert!(set.problems().is_empty(), "{:?}", set.problems());
    assert_eq!((set.notations.len(), set.acronyms.len(), set.styles.len(), set.groups.len()), (8, 3, 1, 7));
    assert_eq!(set.keywords(), ["turbulence"]);
    let written = set.to_toml();
    let read = NotationSet::from_toml(&written).unwrap();
    assert_eq!(read, set, "{written}");
    assert_eq!(read.to_toml(), written, "written the same a second time");
    for language in ["en", "fr", ""] {
        assert!(set.to_latex(language, LatexTarget::NomenclAcro, "", &|_| None).is_ok());
        assert!(set.to_latex(language, LatexTarget::Glossaries, "", &|_| None).is_ok());
        assert!(set.to_typst(language).contains("#let velocity"));
    }
    // An unknown language is the file's first one.
    assert_eq!(set.to_typst("de"), set.to_typst("en"));
    assert_ne!(set.to_typst("fr"), set.to_typst("en"));
}

/// What is wrong in a file is said without losing the file.
#[test]
fn the_mistakes_of_a_file_are_named() {
    // Not TOML: an error with the line; TOML of the wrong shape: each problem by name.
    let Err(NotationError::Toml(message)) = NotationSet::from_toml("[notations.speed\nsymbol = 'c'\n") else {
        panic!("not TOML")
    };
    assert!(message.contains("line 1"), "{message}");
    let wrong = "languages = 'en'\nnotations = 3\n[styles]\nvect = 'bold'\n[acronyms.cfd]\nshort = 3\nlong = { en = 'x', latex = 'y' }\n[groups]\nsymbols = 'Symbols'\n";
    let Err(NotationError::Invalid(problems)) = NotationSet::from_toml(wrong) else { panic!("invalid") };
    for part in [
        "languages: must be a list",
        "notations: must be a table",
        "style \"vect\": must be a table",
        "acronym \"cfd\": short must be a string or a table",
        "long mixes languages and formats",
        "group \"symbols\": must be a table",
    ] {
        assert!(problems.iter().any(|p| p.to_string().contains(part)), "`{part}` is not among {problems:#?}");
    }
    // Nothing, and a file of comments, are an empty set in English.
    for empty in ["", "# nothing yet\n"] {
        let set = NotationSet::from_toml(empty).unwrap();
        assert_eq!((set.languages.as_slice(), set.notations.len()), (["en".to_string()].as_slice(), 0));
    }
}

/// On disk: no file is no set, a broken file an error naming it, and a save reads back.
#[test]
fn a_set_is_saved_to_a_folder_and_loaded_from_it() {
    let set = NotationSet::from_toml(DOCUMENTED).unwrap();
    let dir = std::env::temp_dir().join(format!("decker-notations-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(NotationSet::load(&dir).unwrap(), None);
    set.save(&dir).unwrap();
    assert_eq!(NotationSet::load(&dir).unwrap(), Some(set.clone()));
    std::fs::write(dir.join(NOTATIONS_FILE), "[notations.x1]\nsymbol = 'x'\n").unwrap();
    assert!(matches!(NotationSet::load(&dir), Err(NotationError::Invalid(_))));
    assert!(matches!(set.save(&dir.join("nothing")), Err(NotationError::Io(path, _)) if path.contains("nothing")));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn typst_defines_each_item_after_what_it_uses() {
    let set = NotationSet::from_toml(EXAMPLE).unwrap();
    let typ = set.to_typst("fr");
    assert!(typ.contains("#let vect = (arg1) => $bold(#(arg1))$"));
    assert!(typ.contains("#let velocity = $vect(u)$"));
    assert!(typ.contains("#let norm = (arg1) => $lr(|| #(arg1) ||)$"));
    let (delta, re) = (typ.find("#let blthickness").unwrap(), typ.find("#let redelta").unwrap());
    assert!(delta < re, "a notation comes after the one it uses");
    assert!(typ.contains(r#"#let redelta = $italic("Re")_(#blthickness)$"#));
    assert!(
        typ.contains(r#"#let cfd = notation-acronym("cfd", notation-in-language([MFN], ("en": [CFD],)), notation-in-language([mécanique des fluides numérique], ("en": [computational fluid dynamics],)), expand: true)"#),
        "an acronym follows the language where it is used: {typ}"
    );
    assert!(typ.contains("expand: false"), "an abbreviation never expands");
    assert!(typ.contains("title: [Symboles]") && typ.contains("description: [Vitesse]"));
    assert!(
        typ.contains("description: [Reynolds number based on #blthickness]"),
        "the default language when untranslated"
    );
    assert!(typ.contains("symbol: norm(std.sym.dot.c)"));
    assert!(set.to_typst("").contains("description: [Velocity]"));
}

#[test]
fn prefixed_names_are_namespaces() {
    let set = NotationSet::from_toml(PREFIXED).unwrap();
    let names: Vec<&str> = set.notations.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["speed", "blq.thickness", "blq.re", "jet.thickness", "ratio"]);
    assert_eq!(set.acronyms[0].name, "blq.bl");
    assert_eq!(NotationSet::from_toml(&set.to_toml()).unwrap(), set, "{}", set.to_toml());
    assert!(set.to_toml().contains("[notations.blq.thickness]"));

    let files = set.to_typst_files("");
    let get =
        |name: &str| files.iter().find(|(n, _)| n == name).map(|(_, t)| t.as_str()).unwrap_or_else(|| panic!("{name}"));
    assert_eq!(files[0].0, NOTATIONS_MODULE);
    assert!(get("notations.typ").contains(
        "#import \"notations-one-word.typ\": *\n#import \"notations-blq.typ\" as blq\n#import \"notations-jet.typ\" as jet"
    ));
    assert!(get("notations-blq.typ").contains("blqthickness as thickness, blqre as re, blqbl as bl"));
    let defs = get("notations-one-word.typ");
    assert!(defs.contains("#let blqthickness = $delta$") && defs.contains("#let blqre = (arg1) => $R_(#(arg1))$"));
    assert!(defs.contains("#let ratio = $#blqthickness / #jetthickness + blqre(x)$"), "{defs}");

    let tex = set.to_latex("", LatexTarget::NomenclAcro, "", &|_| None).unwrap();
    assert!(tex.contains(r"\newcommand{\blqthickness}{\ensuremath{\delta}}"), "{tex}");
    assert!(tex.contains(r"\newcommand{\ratio}{\ensuremath{{\blqthickness} / {\jetthickness} + \blqre(x)}}"));
    assert!(tex.contains(r"\DeclareAcronym{blqbl}"));

    // Two prefixes that differ by capitals only are two files, on every system.
    let alike = NotationSet::from_toml("[notations.re.xx]\nsymbol = 'x'\n[notations.Re.yy]\nsymbol = 'y'\n").unwrap();
    let names: Vec<String> = alike.to_typst_files("").into_iter().map(|(name, _)| name.to_lowercase()).collect();
    assert_eq!(names.iter().collect::<std::collections::BTreeSet<_>>().len(), 4, "{names:?}");

    // Without prefixes: one file, as before.
    assert_eq!(NotationSet::from_toml("[notations.speed]\nsymbol = 'u'\n").unwrap().to_typst_files("").len(), 1);
    // In one word the names must still differ.
    let clash =
        NotationSet::from_toml("[notations.blqre]\nsymbol = 'x'\n[notations.blq.re]\nsymbol = 'y'\n").unwrap_err();
    assert!(clash.to_string().contains("written in one word (blqre)"), "{clash}");
}

#[test]
fn problems_name_the_entry() {
    let bad = "[notations.x1]\nsymbol = 'x'\n[notations.speed]\nsymbol = '@{nothing}'\ngroup = 'none'\n[notations.aa]\nsymbol='@{bb}'\n[notations.bb]\nsymbol='@{aa}'\n";
    let Err(NotationError::Invalid(problems)) = NotationSet::from_toml(bad) else { panic!("invalid") };
    let has = |s: &str| problems.iter().any(|p| p.to_string().contains(s));
    assert!(has("\"x1\": a name is two letters or more"), "{problems:?}");
    assert!(has("refers to \"nothing\"") && has("its group \"none\" does not exist"));
    assert!(has("refers to itself"));
}

#[test]
fn keywords_select_entries_and_what_they_use() {
    let mut set = NotationSet::from_toml(EXAMPLE).unwrap();
    set.notations[1].keywords = vec!["thesis".into()]; // redelta, which uses blthickness
    set.notations[0].keywords = vec!["other".into()];
    let sub = set.subset(&["thesis".to_string()]);
    let names: Vec<&str> = sub.notations.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["redelta", "blthickness", "norm"], "with a keyword, used, and entries without any");
    assert_eq!(sub.acronym_names(), ["wrt"]);
    assert_eq!(set.keywords(), ["numerics", "other", "thesis"]);
}

#[test]
fn entries_are_added_renamed_and_removed() {
    let mut s = set();
    let mut delta = s.notations[0].clone();
    delta.name = "thickness".into();
    s.put(Some("delta"), Entry::Notation(delta)).unwrap();
    assert_eq!(s.notations[1].symbol.0[0].1.typst, "R_(@{thickness})", "references follow a rename");
    assert_eq!(s.notations[1].description.0[1].1.typst, "Basé sur @{thickness}");
    let mut style = s.styles[0].clone();
    style.name = "vector".into();
    s.put(Some("vect"), Entry::Style(style)).unwrap();
    assert_eq!(s.notations[1].style, "vector");
    assert!(s.remove("thickness").unwrap_err().to_string().contains("used by re"));
    assert!(
        s.put(
            None,
            Entry::Notation(Notation {
                name: "cfd".into(),
                symbol: Translated::single("en", Rendered::both("c")),
                ..Default::default()
            })
        )
        .is_err(),
        "a taken name"
    );
    let bad = Notation {
        name: "speed".into(),
        symbol: Translated::single("en", Rendered::both("@{nothing}")),
        ..Default::default()
    };
    assert!(s.put(None, Entry::Notation(bad)).unwrap_err().to_string().contains("nothing"));
    assert_eq!(s.notations.len(), 2, "an invalid edit changes nothing");
    s.remove("re").unwrap();
    s.remove("thickness").unwrap();
    assert!(s.notations.is_empty());
    assert_eq!(s.free_name("cfd"), "cfdb");
}

#[test]
fn groups_and_languages() {
    let mut s = set();
    s.put_group(
        Some("sym"),
        Group {
            key: "symbols".into(),
            title: Translated(vec![("en".into(), Rendered::both("Symbols"))]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(s.groups.iter().map(|g| g.key.as_str()).collect::<Vec<_>>(), ["symbols", "symbols.greek"]);
    assert_eq!(s.notations[0].group, "symbols.greek", "entries follow their group");
    assert!(s.put_group(None, Group { key: "a b".into(), ..Default::default() }).is_err());
    s.remove_group("symbols.greek").unwrap();
    assert_eq!(s.notations[0].group, "symbols", "entries go to the parent");
    s.set_languages(vec!["en".into()]).unwrap();
    assert_eq!(s.notations[1].description.0.len(), 1, "the removed language's texts go");
    assert!(s.set_languages(vec![]).is_err());
    assert!(NotationSet::from_toml(&s.to_toml()).is_ok());
}

#[test]
fn nomencl_and_acro() {
    let s = NotationSet::from_toml(FOR_LATEX).unwrap();
    let tex = s.to_latex("fr", LatexTarget::NomenclAcro, "", &|_| None).unwrap();
    assert!(tex.contains(r"\newcommand{\vect}[1]{\ensuremath{\boldsymbol{#1}}}"), "{tex}");
    assert!(tex.contains(r"\newcommand{\velocity}{\ensuremath{\vect{u}}}"));
    assert!(tex.contains(r"\newcommand{\norm}[1]{\ensuremath{\left\lVert #1 \right\rVert}}"));
    let (delta, re) = (tex.find(r"\newcommand{\blthickness}").unwrap(), tex.find(r"\newcommand{\redelta}").unwrap());
    assert!(delta < re, "a command after the one it uses");
    assert!(tex.contains(r"\newcommand{\redelta}{\ensuremath{\mathit{Re}_{{\blthickness}}}}"));
    // The nomenclature: A without group, then a letter per group, each in the order of the file; titles as nomencl groups.
    assert!(tex.contains(r"  \nomenclature[A002]{$\norm{\cdot}$}{}%"));
    assert!(tex.contains(r"  \nomenclature[A001]{$\redelta$}{Reynolds number based on {\blthickness}, in \ac{cfd}}%"));
    assert!(tex.contains(r"  \nomenclature[B001]{$\velocity$}{Vitesse\nomunit{\si{\metre\per\second}}}%"));
    assert!(tex.contains(r"\@namedef{notation@group@B}{\item[\large\bfseries Symboles]}"));
    assert!(tex.contains(r"\@namedef{notation@group@C}{\item[\bfseries Lettres grecques]}"));
    assert!(tex.contains(
        r"\DeclareAcronym{cfd}{short = {MFN}, long = {mécanique des fluides numérique}, tag = {notation-acronyms}, sort = {001}}"
    ));
    assert!(tex.contains(r"\DeclareAcronym{wrt}{short = {w.r.t\acdot}, long = {with respect to}, tag = {notation-none}, sort = {002}, first-style = short}"));
    assert!(tex.contains("  \\printacronyms[include=notation-none, heading=none, display=all]%\n  \\notationheading{\\notationtoplevel}{Acronyms}%\n  \\printacronyms[include=notation-acronyms, heading=none, display=all]%"));
}

#[test]
fn glossaries_extra() {
    let s = NotationSet::from_toml(FOR_LATEX).unwrap();
    let gls = s.to_latex("", LatexTarget::Glossaries, "providecommand", &|_| None).unwrap();
    assert!(gls.contains(r"\providecommand{\velocity}{\ensuremath{\vect{u}}}"));
    assert!(gls.contains(r"\newglossary*{notation-symbols.greek}{Greek letters}"));
    assert!(gls.contains(r"\newglossaryentry{velocity}{type=notation-symbols, name={$\velocity$}, description={Velocity}, sort={001}, symbol={\si{\metre\per\second}}}"));
    assert!(gls.contains(r"in \gls{cfd}}"));
    assert!(gls.contains(r"\newacronym[type=notation-acronyms, sort={001}]{cfd}{CFD}{computational fluid dynamics}"));
    assert!(gls.contains(
        r"\newabbreviation[type=notation-none, sort={003}, category=abbreviation]{wrt}{w.r.t.}{with respect to}"
    ));
    assert!(gls.contains("style=long4col") && gls.contains("style=long,"));
}

#[test]
fn a_symbol_with_placeholders_takes_arguments_without_being_told() {
    let text = "[notations.norm]\nsymbol = 'lr(|| #1 ||)'\n[notations.ratio]\nsymbol = '#1 / #2'\n\
        [notations.speed]\nsymbol = 'u'\n[notations.fixed]\narguments = 0\nsymbol = '#1'\n";
    let set = NotationSet::from_toml(text).expect("a valid file");
    let arguments = |name: &str| set.notations.iter().find(|n| n.name == name).map(|n| n.arguments);
    assert_eq!(arguments("norm"), Some(1));
    assert_eq!(arguments("ratio"), Some(2));
    assert_eq!(arguments("speed"), Some(0));
    // What the file says wins.
    assert_eq!(arguments("fixed"), Some(0));
}

/// A file whose symbol and units differ per language, in each of the written forms.
const PER_LANGUAGE: &str = r#"
languages = ["en", "fr"]

[notations.same]
symbol = 'u'
description = { en = "Velocity", fr = "Vitesse" }

[notations.per-format]
symbol = { latex = '\vec{u}', typst = 'arrow(u)' }

[notations.per-language]
symbol = { en = 'u', fr = 'v' }
units = { en = '0.5 m/s', fr = '0,5 m/s' }
description = "Speed"

[notations.both]
symbol = { en = 'a', fr = { latex = '\alpha', typst = 'alpha' } }
"#;

#[test]
fn a_symbol_may_differ_per_language_and_falls_back_on_the_default_language() {
    let file = PER_LANGUAGE.replace("per-format", "performat").replace("per-language", "perlanguage");
    let set = NotationSet::from_toml(&file).unwrap();
    let typst_en = set.to_typst("en");
    let typst_fr = set.to_typst("fr");
    assert!(typst_en.contains("#let same = $u$") && typst_fr.contains("#let same = $u$"), "one symbol for all");
    // A symbol that differs is chosen where it is printed, the document's as the default.
    assert!(typst_en.contains(r#"#let perlanguage = notation-in-language($u$, ("fr": $v$,))"#), "{typst_en}");
    assert!(typst_fr.contains(r#"#let perlanguage = notation-in-language($v$, ("en": $u$,))"#));
    assert!(typst_en.contains(r#"#let both = notation-in-language($a$, ("fr": $alpha$,))"#));
    let latex = |language| set.to_latex(language, LatexTarget::NomenclAcro, "", &|_| None).unwrap();
    assert!(latex("en").contains(r"\newcommand{\both}{\ensuremath{a}}"));
    assert!(latex("fr").contains(r"\newcommand{\both}{\ensuremath{\alpha}}"));
    assert!(latex("fr").contains(r"\nomunit{0,5 m/s}") && latex("en").contains(r"\nomunit{0.5 m/s}"));
    // With the babel names of the languages loaded, a symbol that differs is a switch, the
    // document's symbol last; the lists stay in the document's language.
    let babel = |language: &str| (language == "fr").then(|| String::from("french"));
    let switched = set.to_latex("en", LatexTarget::NomenclAcro, "", &babel).unwrap();
    assert!(switched.contains(r"\newcommand{\perlanguage}{\ensuremath{\iflanguage{french}{v}{u}}}"), "{switched}");
    assert!(switched.contains(r"\newcommand{\same}{\ensuremath{u}}"));
    assert!(switched.contains(r"\providecommand{\iflanguage}[3]{#3}"), "without babel, the document's symbol");
    assert!(switched.contains(r"\nomunit{0.5 m/s}"));
    assert!(!latex("en").contains("iflanguage"), "no switch without babel names");
    // The descriptions fall back on their own, independently of the symbols: a French
    // reader gets the English description of `perlanguage` and its French symbol.
    assert!(typst_fr.contains("description: [Speed]"), "{typst_fr}");
}

#[test]
fn per_language_symbols_are_written_back_as_they_were_read() {
    let set = NotationSet::from_toml(PER_LANGUAGE.replace("per-", "per").as_str()).unwrap();
    let text = set.to_toml();
    assert!(text.contains("symbol = \"u\"\n"), "{text}");
    assert!(text.contains("symbol = { en = \"u\", fr = \"v\" }"), "{text}");
    assert!(text.contains(r#"symbol = { en = "a", fr = { latex = '\alpha', typst = "alpha" } }"#), "{text}");
    assert_eq!(NotationSet::from_toml(&text).unwrap(), set);
}

#[test]
fn a_symbol_missing_in_the_default_language_is_a_problem_and_the_default_moves_the_single_one() {
    let refused = NotationSet::from_toml("languages = ['en', 'fr']\n[notations.aa]\nsymbol = { fr = 'v' }\n");
    assert!(refused.unwrap_err().to_string().contains("the symbol is missing"));
    let mut set = NotationSet::from_toml("languages = ['en', 'fr']\n[notations.aa]\nsymbol = 'u'\n").unwrap();
    set.set_languages(vec!["fr".into(), "en".into()]).unwrap();
    assert_eq!(set.notations[0].symbol.0[0].0, "fr", "a symbol for every language stays so");
    let mut per =
        NotationSet::from_toml("languages = ['en', 'fr']\n[notations.aa]\nsymbol = { en = 'u', fr = 'v' }\n").unwrap();
    per.set_languages(vec!["fr".into(), "en".into()]).unwrap();
    assert!(per.set_languages(vec!["en".into()]).is_ok(), "the English text suffices");
    let mut only =
        NotationSet::from_toml("languages = ['en', 'fr']\n[notations.aa]\nsymbol = { en = 'u', fr = 'v' }\n").unwrap();
    only.set_languages(vec!["fr".into()]).unwrap();
    assert_eq!(only.notations[0].symbol.0, [("fr".to_string(), Rendered::both("v"))], "English is dropped");
}

#[test]
fn a_notation_named_like_a_number_without_dimension_is_upright() {
    let set =
        NotationSet::from_toml("[notations.Nu]\nsymbol = { typst = 'Nu', latex = '\\mathrm{Nu}_x' }\n").expect("read");
    assert_eq!(set.notations[0].symbol.0[0].1, Rendered { typst: "\"Nu\"".into(), latex: "\\mathrm{Nu}_x".into() });
}
