use decker_science::notations::NOTATIONS_MODULE;

use super::*;

/// What is found in a source, as text.
fn found(source: &str, modules: &[(&str, &str)]) -> Vec<String> {
    let text = |piece: Piece| match piece.place {
        Place::Here(range) => source[range].trim().to_string(),
        Place::Module(path) => path,
    };
    pieces(&Source::detached(source), modules).into_iter().map(text).collect()
}

#[test]
fn what_decker_writes_and_plain_code_are_let_through() {
    let plain = [
        "#import \"decker.typ\"\n#show: decker.document.with(meta: (\"title\": [T]), first: 1501)\n= One",
        "Hello $x^2 + arrow.r.long + vec(1, 2) + #text(red)[a]$",
        "$display(text(fill: #rgb(\"#c00000\"), a + b) = c)$",
        "#let depth = $h$\nThe $depth$ and #depth.",
        "#rect(width: 2cm, fill: blue.lighten(50%))[a]",
        "#counter(page).update(1200)#counter(figure.where(kind: table)).update(2)",
        "#set text(size: 1.5em)\n#show heading: set text(red)\nA",
        "#table(columns: 2, table.cell(colspan: 2)[a], [b], [c])",
        "#let pair(a, b) = $(partial #a)/(partial #b)$\n$ pair(u, x) + pair(pair(u, x), y) $",
        "#let wide(body) = { let inner = pad(1em, body); block(inset: 2 * 3pt, inner) }\n#wide[#wide[a]]",
    ];
    for source in plain {
        assert!(found(source, &[]).is_empty(), "{source}: {:?}", found(source, &[]));
    }
}

#[test]
fn code_that_may_not_end_is_found_where_it_is() {
    let cases = [
        ("A $x + #range(1000000000000).len()$ b", "#range(1000000000000).len()"),
        ("A #while true {} b", "#while true {}"),
        ("A #for x in (1, 2) [a] b", "#for x in (1, 2) [a]"),
        ("#rect[a #lorem(9) b]", "#lorem(9)"),
        ("#context counter(page).get()", "#context counter(page).get()"),
        ("#import \"@preview/cetz:0.5.2\"", "#import \"@preview/cetz:0.5.2\""),
        ("#import \"other.typ\"", "#import \"other.typ\""),
        ("#include \"other.typ\"", "#include \"other.typ\""),
        ("#counter(page).update(n => range(n))", "#counter(page).update(n => range(n))"),
        ("#eval(\"1\")", "#eval(\"1\")"),
        ("#calc.pow(10, 9)", "#calc.pow(10, 9)"),
        ("#show \"a\": \"bb\"", "#show \"a\": \"bb\""),
        ("#show heading: it => it + it", "#show heading: it => it + it"),
        ("#(\"ab\" * 900)", "#(\"ab\" * 900)"),
        ("#((1,) * 900)", "#((1,) * 900)"),
        ("#grid(columns: 100000)", "#grid(columns: 100000)"),
        ("#rect(width: 1e30pt)", "#rect(width: 1e30pt)"),
        ("#box(width: 1000000000pt)", "#box(width: 1000000000pt)"),
        ("#let x = range(9)\nA", "#let x = range(9)"),
        ("#let f(x) = f(x)\nA #f[a]", "#f[a]"),
        ("#let text(x) = text(x)\nA #text[a]", "#text[a]"),
        ("#let f(x) = [#x]\n#let g = f\n#g[a]", "#let g = f|#g[a]"),
        ("#let twice(f, x) = f(f(x))\n#twice(rect, [a])", "#twice(rect, [a])"),
        ("#let decker = (x: range(9))\n#decker.x()", "#let decker = (x: range(9))|#decker.x()"),
        ("#let f(x) = { let g(y) = [#x #y]; g[a] }\n#f[a]", "#f[a]"),
        ("/*own*/\n#rect[]\n/*end*/ A", "#rect[]"),
        ("/*own*/\n#rect[] A", "#rect[] A"),
    ];
    for (source, expected) in cases {
        assert_eq!(found(source, &[]).join("|"), expected, "{source}");
    }
}

#[test]
fn functions_that_double_what_they_are_given_are_followed() {
    let twice = "#let twice(x) = $#x #x$\n";
    let nested = |depth: usize| format!("$ {}a{} $", "twice(".repeat(depth), ")".repeat(depth));
    assert!(found(&format!("{twice}{}", nested(8)), &[]).is_empty());
    assert_eq!(found(&format!("{twice}{}", nested(30)), &[]).len(), 1);
    // The same through a chain of definitions.
    let mut chain = String::from("#let a0 = [x]\n");
    for rank in 1..40 {
        chain.push_str(&format!("#let a{rank} = [#a{} #a{}]\n", rank - 1, rank - 1));
    }
    chain.push_str("#a39");
    assert!(!found(&chain, &[]).is_empty());
    // And a little of it many times.
    assert!(!found(&format!("{twice}{}", nested(10).repeat(400)), &[]).is_empty());
}

#[test]
fn a_module_is_read_once_and_its_functions_are_known_by_name() {
    let import = "#import \"definitions.typ\"\n#import \"definitions.typ\": *\n";
    let modules = [("definitions.typ", "#let note(body) = block(fill: red, body)\n#let bad(n) = range(n)\n")];
    assert!(found(&format!("{import}#note[a] #definitions.note[b]"), &modules).is_empty());
    assert_eq!(found(&format!("{import}#bad(3)"), &modules), ["#bad(3)"]);
    let runs = [("definitions.typ", "#let all = range(1000000000000)\n")];
    assert_eq!(found(import, &runs), ["definitions.typ"]);
}

#[test]
fn a_module_with_a_name_of_its_own_is_known_by_it() {
    let modules = [
        ("all.typ", "#import \"one.typ\" as two\n"),
        ("one.typ", "#let note(body) = $bold(body)$\n#let bad(n) = range(n)\n#let twice(f) = $f(#9)$\n"),
    ];
    for import in ["#import \"one.typ\" as two\n", "#import \"all.typ\": *\n"] {
        let of = |code: &str| found(&format!("{import}{code}"), &modules);
        assert!(of("$two.note(x)$ #two.note[a]").is_empty(), "{import}");
        assert_eq!(of("#two.bad(3)"), ["#two.bad(3)"]);
        assert_eq!(of("$two.bad(3)$"), ["two.bad(3)"]);
        assert_eq!(of("$two.twice(two.bad)$"), ["two.twice(two.bad)"], "a function that is given");
    }
    // Two that import one another.
    let round = [("a.typ", "#import \"b.typ\": *\n"), ("b.typ", "#import \"a.typ\": *\n")];
    assert!(!found("#import \"a.typ\": *\n", &round).is_empty());
}

#[test]
fn all_of_typst_is_not_let_through_in_a_formula() {
    for code in ["std.eval(#\"range(9)\")", "std.range(#9)", "std.lorem(#9)", "std.eval"] {
        assert_eq!(found(&format!("${code}$"), &[]), [code]);
    }
    assert!(found("$std.text(x)$", &[]).is_empty());
}

#[test]
fn the_notations_of_a_document_are_plain() {
    let set = NotationSet::from_toml(
        "[styles.vector]\ntemplate = 'bold(#1)'\n[notations.vel]\nsymbol = 'vector(u)'\n\
         [notations.at]\nsymbol = '#1_(#2)'\narguments = 2\n[acronyms.pde]\nshort = 'PDE'\nlong = 'equation'\n",
    )
    .expect("notations");
    let text = set.to_typst("en");
    let import = format!("#import \"{NOTATIONS_MODULE}\": *\n$ vel + at(vel, 2) $ #pde #notation-nomenclature()");
    assert!(found(&import, &[(NOTATIONS_MODULE, text.as_str())]).is_empty());
    // With the page of the first use of each symbol too.
    let marked = "#import \"decker.typ\"\n#import \"notations.typ\": *\n#decker.first-use(\"vel\")$ vel $ \
                  #notation-nomenclature(marked: true, page: decker.first-page)";
    assert_eq!(found(marked, &[(NOTATIONS_MODULE, text.as_str())]), [""; 0]);
    // Not one with code in its symbol.
    let text = text.replace("bold", "#range(9)");
    assert!(!found(&import, &[(NOTATIONS_MODULE, text.as_str())]).is_empty());
}

#[test]
fn a_piece_alone_has_the_definitions_before_it_and_says_whether_it_reads_the_document() {
    let source =
        "#import \"decker.typ\"\n#show: decker.document.with()\nText\n\n/*own*/\n#let many(n) = range(n)\n/*end*/\n\n\
                  #decker.note([#let step = 1\nA $x + many(3)$]) B #many(4)\n\n/*own*/\n#context here()\n/*end*/";
    let found = pieces(&Source::detached(source), &[]);
    let alone: Vec<&str> = found.iter().map(|piece| piece.alone.as_str()).collect();
    let (start, f) = ("#import \"decker.typ\"\n", "\n#let many(n) = range(n)\n\n");
    assert_eq!(
        alone,
        [
            format!("{start}{f}"),
            format!("{start}{f}#let step = 1\n$ many(3) $\n"),
            format!("{start}{f}#many(4)\n"),
            format!("{start}{f}\n#context here()\n\n"),
        ]
    );
    let reads: Vec<bool> = found.iter().map(|piece| piece.reads_document).collect();
    assert_eq!(reads, [false, false, false, true]);
}

#[test]
fn what_reads_the_document_is_told() {
    let reads = |code: &str| pieces(&Source::detached(marked(code)), &[])[0].reads_document;
    for code in [
        "#query(heading)",
        "#read(\"a.csv\")",
        "#show \"a\": \"b\"",
        "#set heading(numbering: n => [])",
        "#import \"a.typ\"",
    ] {
        assert!(reads(code), "{code}");
    }
    for code in [
        "#import \"@preview/cetz:0.5.2\"",
        "#set heading(numbering: \"1.\")",
        "#show heading: set text(red)",
        "#range(3)",
    ] {
        assert!(!reads(code), "{code}");
    }
}
