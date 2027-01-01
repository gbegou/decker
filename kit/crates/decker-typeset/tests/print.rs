//! What is printed, read from the pages: the numbers of the sections, figures, tables, listings,
//! formulas and theorems, the references to them, and the citations, in every layout decker
//! comes with.
//!
//! A paper whose text says "Figure 2" when the figure is printed with number 1 is wrong without
//! anything failing: only the page shows it. So each reference is compared with the number
//! printed where it leads; no two things of a kind have the same number; and what each layout
//! prints is kept in `golden/printed.txt`, where a change of style shows.
//! `DECKER_GOLDEN=write cargo test -p decker-typeset --test all print::` writes that file, to be read
//! before it is kept.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use decker_layout::{offered, Layout};
use decker_typeset::{Engine, Files, Options};

/// A paper where everything has a number, and is named before it is printed or after. Each
/// reference is between `Q<label>` and `.`, so that it is found again on the page.
const PAPER: &str = r#"+++
title = "Numbers"
bibliography = ["refs.bib"]
+++

# First {#sec:a}

Qfigb @fig:b . Qtaba @tab:a . Qeqb @eq:b . Qthmb @thm:b . Qsecc @sec:c . Qsecd @sec:d .

$$ a = b $$ {#eq:a}

$$ m = n $$ {.unnumbered}

$$ c = d $$ {#eq:b}

![Alpha.](p.png){#fig:a width="20%"}

![Beta.](p.png){#fig:b width="20%"}

## Below {#sec:b}

Cited [@knuth1984] and [@lamport1994] and [@knuth1984].

| X | Y |
|---|---|
| 1 | 2 |

: Gamma. {#tab:a}

::: {#thm:a .theorem}
Delta.
:::

::: {#thm:b .theorem}
Epsilon.
:::

# Second {#sec:c}

Qfiga @fig:a . Qeqa @eq:a . Qthma @thm:a . Qsecb @sec:b . Qeqc @eq:c . Qeqd @eq:d .
Qeqe @eq:e . Qfigc @fig:c . Qlsta @lst:a . Qlstb @lst:b .

$$ e = f $$ {#eq:c}

```python
x = 1
```

: Zeta. {#lst:a}

# Thanks {.unnumbered}

$$ g = h $$ {#eq:d}

# Extra {#sec:d .appendix}

$$ p = q $$ {#eq:e}

![Iota.](p.png){#fig:c width="20%"}

```python
y = 2
```

: Kappa. {#lst:b}
"#;

/// What is printed beside the number of each thing: the words of its caption, its formula, its title.
const PRINTED: &[(&str, &str)] = &[
    ("sec:a", "First"),
    ("sec:b", "Below"),
    ("sec:c", "Second"),
    ("sec:d", "Extra"),
    ("fig:a", "Alpha."),
    ("fig:b", "Beta."),
    ("fig:c", "Iota."),
    ("tab:a", "Gamma."),
    ("lst:a", "Zeta."),
    ("lst:b", "Kappa."),
    ("thm:a", "Delta."),
    ("thm:b", "Epsilon."),
    ("eq:a", "𝑎 = 𝑏"),
    ("eq:b", "𝑐 = 𝑑"),
    ("eq:c", "𝑒 = 𝑓"),
    ("eq:d", "𝑔 = ℎ"),
    ("eq:e", "𝑝 = 𝑞"),
];

/// The two entries cited.
const ENTRIES: &str = "@book{knuth1984, author = {Knuth, Donald}, title = {The Book}, publisher = {P}, year = 1984}\n\
                     @book{lamport1994, author = {Lamport, Leslie}, title = {Another}, publisher = {P}, year = 1994}\n";

/// The paper typeset in a layout, as the words of its pages.
fn printed(engine: &Engine, layout: &Layout) -> String {
    let files = Files::none()
        .with("refs.bib", ENTRIES.as_bytes().to_vec())
        .with("p.png", include_bytes!("samples/tank.png").to_vec());
    let mut document = decker_doc::format::read(PAPER, &BTreeSet::new()).expect("a document");
    document.layout = layout.clone();
    let options = Options::default().with_bibliography(ENTRIES);
    let done = decker_typeset::typeset(engine, &document, &files, &options).expect("typeset");
    assert!(done.compiled.page_text(done.compiled.page_count()).is_none(), "there is no page after the last");
    let pages = (0..done.compiled.page_count()).map(|page| done.compiled.page_text(page).expect("a page"));
    pages.collect::<Vec<_>>().join("\n")
}

/// The reference of the text to a label, as it is printed: `Figure 2`.
fn reference(text: &str, label: &str) -> Option<String> {
    // In one line: a reference may be cut at the end of one.
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let after = text.split_once(&format!("Q{} ", label.replace(':', "")))?.1;
    after.split_once(" .").map(|(said, _)| said.to_string())
}

/// The number printed with a thing, with its word: `Figure 2`, `(2.1)`, `A`.
fn target(text: &str, beside: &str) -> Option<String> {
    // The last place: the first one may be the running head or a list.
    let lines: Vec<&str> = text.lines().collect();
    let at = lines.iter().rposition(|line| line.contains(beside) && !line.contains("Qfig") && !line.contains("Qeq"))?;
    // The number of a chapter is over its title, and so is that of a table of some journals.
    let over = at
        .checked_sub(1)
        .map(|over| lines[over])
        .filter(|over| ["Chapter ", "Appendix ", "TABLE "].iter().any(|word| over.starts_with(word)));
    let line = if lines[at].trim() == beside { over.unwrap_or(lines[at]) } else { lines[at] };
    Some(line.replace(beside, "").trim().trim_end_matches([':', '.', ' ']).to_string())
}

/// The number alone: `2.1` of `Equation (2.1)`.
fn number(printed: &str) -> &str {
    let last = printed.rsplit(' ').next().unwrap_or_default();
    last.trim_matches(['(', ')', '.', ':'])
}

/// What a layout prints, a line for each thing; every reference is checked on the way.
fn digest(name: &str, text: &str, own_numbers: bool) -> String {
    let mut out = String::new();
    let mut taken: BTreeMap<(&str, String), &str> = BTreeMap::new();
    for (label, beside) in PRINTED {
        let there = target(text, beside).unwrap_or_else(|| panic!("{name}: {label} is not printed in\n{text}"));
        assert!(!number(&there).is_empty(), "{name}: {label} has no number in\n{text}");
        // A section and an appendix, or two formulas, with one number: a reference says nothing.
        let kind = label.split(':').next().unwrap_or_default();
        // A heading that prints its own number only is told from the others by the one above it.
        let place =
            if own_numbers && *label == "sec:b" { format!("I.{}", number(&there)) } else { number(&there).to_string() };
        if let Some(other) = taken.insert((kind, place), label) {
            panic!("{name}: {other} and {label} are both printed {there:?}");
        }
        let _ = write!(out, "  {label}: {there}");
        // The text names everything but its first section.
        if *label != "sec:a" {
            let said = reference(text, label).unwrap_or_else(|| panic!("{name}: no reference to {label} in\n{text}"));
            // A heading may print its own number only: `A.` for what is named Section I.A.
            let own = own_numbers && *label == "sec:b" && number(&said) == format!("I.{}", number(&there));
            assert!(
                own || number(&said) == number(&there),
                "{name}: the reference to {label} says {said:?} for {there:?}\n{text}"
            );
            let _ = write!(out, " <- {said}");
        }
        out.push('\n');
    }
    assert!(!text.contains('?'), "{name}: something cited is not found in\n{text}");
    let cited = text.split_once("Cited ").expect("the citations").1;
    let _ = writeln!(out, "  cited: {}", cited.lines().next().unwrap_or_default());
    let list = text.lines().filter(|line| line.contains("Knuth") || line.contains("Lamport"));
    for line in list.filter(|line| !line.contains("Cited")) {
        let _ = writeln!(out, "  listed: {line}");
    }
    out
}

/// The layouts decker comes with, and one that numbers all it can the other way.
fn layouts() -> Vec<(String, Layout)> {
    let mut layouts: Vec<(String, Layout)> = {
        // A letter does not number its headings.
        let numbered = offered().filter(|base| base.headings.numbered);
        numbered.map(|base| (base.base.clone(), base.clone())).collect()
    };
    let mut other = Layout::default();
    other.numbering.equations_by_section = true;
    other.numbering.figures_by_section = true;
    other.numbering.roman_tables = true;
    other.numbering.equations_left = true;
    layouts.push(("numbers by section, roman tables".to_string(), other));
    layouts
}

#[test]
fn every_reference_prints_the_number_of_what_it_names_in_every_layout() {
    let engine = Engine::new();
    // The layouts that print the same are together.
    let mut same: Vec<(String, Vec<String>)> = Vec::new();
    for (name, layout) in layouts() {
        let said = digest(&name, &printed(&engine, &layout), layout.headings.own_number_only);
        match same.iter_mut().find(|(known, _)| *known == said) {
            Some((_, names)) => names.push(name),
            None => same.push((said, vec![name])),
        }
    }
    let all: Vec<String> = same.iter().map(|(said, names)| format!("{}\n{said}", names.join(", "))).collect();
    let all = all.join("\n");
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/printed.txt");
    if std::env::var("DECKER_GOLDEN").is_ok_and(|value| value == "write") {
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
        std::fs::write(&file, &all).expect("written");
    }
    let kept = std::fs::read_to_string(&file).unwrap_or_default().replace("\r\n", "\n");
    assert_eq!(all, kept, "what is printed changed: see the top of this file");
}
