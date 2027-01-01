//! Round trips: a document written by [`crate::docx::write`] and read back is the same
//! document, but for what the module's documentation lists.

use std::collections::BTreeSet;

use decker_doc::{Document, Printed};

use super::{read, Imported};

/// A picture of one white point, as a PNG file.
pub(super) const PICTURE: [u8; 67] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x00, 0x00, 0x00, 0x00, 0x3a, 0x7e, 0x9b, 0x55, 0x00, 0x00, 0x00, 0x0a, 0x49,
    0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xfa, 0x0f, 0x00, 0x01, 0x05, 0x01, 0x02, 0xcf, 0xa0, 0x2e, 0xcd, 0x00, 0x00,
    0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// Reads a document from its file format.
fn document(text: &str) -> Document {
    decker_doc::format::read(text, &BTreeSet::new()).expect("a document")
}

/// Writes a document as a Word file, with its pictures, and reads it back.
fn round_trip(text: &str) -> (Document, Imported) {
    let place = tempfile::tempdir().expect("a folder");
    std::fs::create_dir_all(place.path().join("figures")).expect("made");
    std::fs::write(place.path().join("figures/tank.png"), PICTURE).expect("written");
    let original = document(text);
    let written = crate::docx::write(&Printed::of(&original), place.path()).expect("written");
    let imported = read(&written.bytes).expect("read");
    (original, imported)
}

/// Asserts that a document comes back as it went, and with nothing to say.
fn same(text: &str) -> Imported {
    let (original, imported) = round_trip(text);
    if imported.document != original {
        let back = decker_doc::format::write(&imported.document).unwrap_or_default();
        let went = decker_doc::format::write(&original).unwrap_or_default();
        panic!("went:\n{went}\ncame back:\n{back}\n{:?}", imported.diagnostics);
    }
    assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
    imported
}

#[test]
fn the_title_block_comes_back() {
    same(
        "+++\ntitle = \"Waves in a *shallow* tank\"\nlanguage = \"en\"\ndate = \"7 December 2026\"\n\
         affiliations = [\"University of Brest\", \"Ifremer\"]\nkeywords = [\"waves\", \"tanks\"]\n\
         abstract = \"We look at *waves*.\"\n\n[[authors]]\nname = \"Ana Le Gall\"\naffiliations = [0, 1]\n\
         email = \"ana@example.org\"\ncorresponding = true\n\n[[authors]]\nname = \"Ben O'Neil\"\n\
         affiliations = [1]\n+++\n\n# Introduction\n\nText.\n",
    );
}

#[test]
fn styles_of_characters_and_headings_come_back() {
    same(
        "+++\nlanguage = \"en\"\n+++\n\n# Deep water\n\nDeep **bold** *italic* [under]{.underline} ~~struck~~ \
         [Small]{.smallcaps} `code` x^2^ H~2~O [red]{color=\"#ff0000\"} [marked]{highlight=\"#ffff00\"} \
         [a link](https://example.org).\n\n## Method {.unnumbered}\n\n### Deeper\n\n> The sea is wide.\n\n\
         Second paragraph.\n",
    );
}

#[test]
fn lists_come_back() {
    same(
        "+++\nlanguage = \"en\"\n+++\n\n1. Weigh the sample.\n    - on the small scale\n    - twice\n\n\
         2. Heat it.\n\n- Wait.\n\nBetween.\n\n3. Three.\n4. Four.\n",
    );
}

#[test]
fn a_table_with_merged_cells_comes_back() {
    same(
        "+++\nlanguage = \"en\"\n+++\n\n| Run | Depth | Time |\n|-----|:-----:|-----:|\n| 1   | 0.4   | 3 |\n\
         | 2   | 0.6   | 4 |\n\n: The runs. {#tab:runs}\n\nSee @tab:runs.\n",
    );
}

#[test]
fn figures_and_their_pictures_come_back() {
    let imported = same(
        "+++\nlanguage = \"en\"\n+++\n\n![The tank.](figures/tank.png){#fig:tank}\n\n\
         See @fig:tank and page @fig:tank.\n",
    );
    assert_eq!(imported.files.len(), 1);
    assert_eq!(imported.files[0].name, "figures/tank.png");
    assert_eq!(imported.files[0].content, PICTURE);
}

#[test]
fn formulas_and_notes_come_back() {
    same(
        "+++\nlanguage = \"en\"\n+++\n\nThe end, where $E = m c^2$.^[A note with $x^2$ and **bold**.]\n\n\
         $$ integral_0^1 e^(-x) dif x = 1 - frac(1, e) $$ {#eq:one}\n\nBy @eq:one and [@eq:one]{.parens}, or -@eq:one.\n\n$$ x = 1 $$\n",
    );
}

#[test]
fn equations_with_letters_come_back() {
    let text = "$$ a = b $$ {#eq:a .lettered}\n\n$$ c = d $$ {#eq:c .aligned}\n\n$$ e = f $$ {#eq:e}\n\nBy @eq:a, @eq:c and @eq:e.\n";
    same(&format!("+++\nlanguage = \"en\"\n+++\n\n{text}"));
}

#[test]
fn tracked_changes_come_back() {
    let (original, imported) = round_trip(
        "+++\nlanguage = \"en\"\n+++\n\nDeep [shallow]{.deletion author=\"Ana\" date=\"2026-12-07T10:00:00Z\"}\
         [wide]{.insertion author=\"Ben\"} water.\n",
    );
    assert_eq!(imported.document, original);
    assert!(!imported.document.meta.track_changes);
    // The one without a date has none in the Word file either, and that is said.
    let said: Vec<_> = imported.diagnostics.iter().map(|one| one.message.as_str()).collect();
    assert_eq!(said, ["Tracked changes without a date in the Word file: 1 of 2."]);
}

#[test]
fn comments_come_back_with_their_replies() {
    same(
        "+++\nlanguage = \"en\"\n\n[[comments]]\nid = 1\ntext = \"Is this the right depth?\"\n\
         author = \"Ben Ruiz\"\ndate = \"2026-12-07T14:30:00Z\"\nresolved = true\n\n\
         [[comments.replies]]\ntext = \"Yes.\"\nauthor = \"Ana\"\n\n[[comments]]\nid = 2\ntext = \"Both.\"\n\
         author = \"Ana\"\n+++\n\nThe [deep **water**]{.comment id=\"1\"} is cold.\n\n[One.]{.comment id=\"2\"}\n\n\
         [Two.]{.comment id=\"2\"}\n",
    );
}

/// Entries cited by the tests.
const REFERENCES: &str = "@article{stokes1847, author={Stokes, G. G.}, title={On the theory of oscillatory waves}, \
     journal={Trans. Camb. Phil. Soc.}, year={1847}}\n\
     @book{airy1845, author={Airy, G. B.}, title={Tides and waves}, publisher={Fellowes}, year={1845}}\n";

#[test]
fn everything_else_comes_back() {
    let text = "+++\nlanguage = \"en\"\nbibliography = [\"references.bib\"]\n+++\n\n\
        # Introduction {#sec:intro}\n\nAs [see @stokes1847, p. 3; @airy1845] and @airy1845 said. See @sec:intro.\n\n\
        ```python\nprint(\"tide\")\nprint(\"ebb\")\n```\n\n: How the tide is printed. {#lst:tide}\n\n\
        ::: {#thm:stokes .theorem name=\"Stokes\"}\nWaves are steep.\n\nThey break.\n:::\n\n\
        ::: {.proof}\nLook at them.\n:::\n\n::: {.lemma}\nSmall.\n:::\n\n\
        ::: {#fig:views .subfigures}\n![From the side](figures/tank.png){#fig:side}\n\
        ![From above](figures/tank.png)\n\nTwo views.\n:::\n\nSee @fig:side.\n\n\
        - An item.\n\n    Under it.\n\n- Another.\n\n# Appendix one {.appendix}\n\nThe end.\n";
    let place = tempfile::tempdir().expect("a folder");
    std::fs::create_dir_all(place.path().join("figures")).expect("made");
    std::fs::write(place.path().join("figures/tank.png"), PICTURE).expect("written");
    std::fs::write(place.path().join("references.bib"), REFERENCES).expect("written");
    let original = document(text);
    let written = crate::docx::write(&Printed::of(&original), place.path()).expect("written");
    let imported = read(&written.bytes).expect("read");
    let back = decker_doc::format::write(&imported.document).unwrap_or_default();
    let went = decker_doc::format::write(&original).unwrap_or_default();
    // The language of code is not said in a Word file.
    let went = went.replace("```python", "```");
    assert_eq!(went, back, "{:?}", imported.diagnostics);
    assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
}

#[test]
fn widths_pages_and_lists_of_the_document_come_back() {
    same(
        "+++\nlanguage = \"en\"\n+++\n\n::: {.contents}\n:::\n\n# Waves\n\n\
         ![The tank.](figures/tank.png){#fig:tank width=\"60%\"}\n\n\\newpage\n\n\
         | Run | Depth |\n|-----|------:|\n| 1   | 0.4   |\n\n: Sideways. {#tab:side .landscape widths=\"30% 70%\"}\n\n\
         ::: {custom-style=\"Key point\"}\nRemember.\n\nAnd this.\n:::\n\n3. Three.\n4. Four.\n",
    );
}

#[test]
fn the_bibliography_and_the_exact_labels_come_back() {
    // A bookmark of Word cannot be named `fig:tank-a` or `doe-2020`: the export keeps
    // the names, and the bibliography file, in a part of its own.
    let text = "+++\nlanguage = \"en\"\nbibliography = [\"references.bib\"]\n+++\n\n\
        ![The tank.](figures/tank.png){#fig:tank-a}\n\nSee @fig:tank-a and [@doe-2020].\n";
    let entries = "@book{doe-2020, author = {Doe, Jane}, title = {Waves}, year = {2020}}\n";
    let place = tempfile::tempdir().expect("a folder");
    std::fs::create_dir_all(place.path().join("figures")).expect("made");
    std::fs::write(place.path().join("figures/tank.png"), PICTURE).expect("written");
    std::fs::write(place.path().join("references.bib"), entries).expect("written");
    let original = document(text);
    let written = crate::docx::write(&Printed::of(&original), place.path()).expect("written");
    let imported = read(&written.bytes).expect("read");
    assert_eq!(imported.document, original, "{:?}", imported.diagnostics);
    let file = imported.files.iter().find(|file| file.name == "references.bib").expect("the bibliography");
    assert_eq!(String::from_utf8_lossy(&file.content), entries);
}

#[test]
fn a_document_with_an_abstract_keeps_its_chapter_of_that_name() {
    same("+++\nlanguage = \"en\"\nabstract = \"We look.\"\n+++\n\n# Résumé {.unnumbered}\n\nOn regarde.\n\n# One\n\nText.\n");
}

/// What citations are after a journey through Word, in a style, with the entries `a` to `e` cited in this order.
fn cited(style: &str, citations: &str) -> String {
    let place = tempfile::tempdir().expect("a folder");
    let one = |key: &str| {
        let family = key.to_uppercase();
        format!(
            "@article{{{key}, author={{{family}oe, J. and Moe, K.}}, title={{On {key}}}, journal={{Tanks}}, volume={{1}}, year={{2001}}}}\n"
        )
    };
    std::fs::write(place.path().join("w.bib"), ["a", "b", "c", "d", "e"].map(one).concat()).expect("written");
    let first = "[@a] [@b] [@c] [@d] [@e]";
    let text = format!(
        "+++\nlanguage = \"en\"\nbibliography = [\"w.bib\"]\n[layout.citations]\nstyle = \"{style}\"\n+++\n\n{first}\n\n{citations}\n"
    );
    let written = crate::docx::write(&Printed::of(&document(&text)), place.path()).expect("written");
    assert_eq!(written.diagnostics, [], "{style}");
    let back = decker_doc::format::write(&read(&written.bytes).expect("read").document).expect("text");
    let paragraphs: Vec<&str> = back.split("\n\n").collect();
    let at = paragraphs.iter().position(|one| *one == first).unwrap_or_else(|| panic!("{style}: {back}"));
    paragraphs[at + 1].trim().to_string()
}

#[test]
fn citations_come_back_as_the_styles_print_them() {
    for style in ["ieee", "elsevier-with-titles", "nature", "vancouver", "apa", "american-physics-society"] {
        for citations in [
            "As [@a; @b; @c; @d] say.",
            "Look (as [@b; @c] do) there.",
            "Look at [@b, p. 3] and [@d].",
            "Look [see @b; also @d, p. 3] there.",
            "Look (like this [@c]).",
            "As @b say, and @d [p. 3] too.",
            "As they say [@a], which is good, (see [@b]) and so on, [@c; @d]; the others [@e] do not.",
        ] {
            assert_eq!(cited(style, citations), citations, "{style}");
        }
    }
}

#[test]
fn panels_of_their_own_widths_come_back_in_their_rows() {
    let panel = |width: &str| format!("![A tank.](figures/tank.png){{width=\"{width}\" alt=\"Tank\"}}\n");
    let panels = panel("30%") + &panel("70%") + &panel("50%");
    same(&format!("::: {{#fig:a .subfigures}}\n{panels}\nAll of them.\n:::\n"));
}

#[test]
fn a_letter_comes_back_with_its_subject_as_the_title() {
    same(
        "+++\ntitle = \"The tank\"\nlanguage = \"fr\"\n\n[layout]\nbase = \"Letter\"\nbase_version = 1\n+++\n\n\
         ::: {custom-style=\"sender\"}\nAna\n:::\n\n::: {custom-style=\"recipient\"}\nMarc\n:::\n\n\
         Bonjour.\n\n::: {custom-style=\"signature\"}\nAna\n:::\n\n::: {custom-style=\"enclosures\"}\nun plan\n:::\n",
    );
}
