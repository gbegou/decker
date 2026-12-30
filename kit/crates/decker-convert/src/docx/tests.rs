//! Tests of the Word export: the package, its parts, and that LibreOffice opens it.
//!
//! The helpers here are shared with `tests_blocks.rs` and `tests_review.rs`.

use std::collections::{BTreeSet, HashMap};
use std::io::Read as _;
use std::path::Path;
use std::process::Command;

use decker_doc::{Document, Printed};

use super::{export, write, Written};

/// A picture of one white point, as a PNG file.
pub(crate) const PICTURE: [u8; 67] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x00, 0x00, 0x00, 0x00, 0x3a, 0x7e, 0x9b, 0x55, 0x00, 0x00, 0x00, 0x0a, 0x49,
    0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xfa, 0x0f, 0x00, 0x01, 0x05, 0x01, 0x02, 0xcf, 0xa0, 0x2e, 0xcd, 0x00, 0x00,
    0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// A document that has a bit of everything.
pub(super) const PAPER: &str = r#"+++
title = "Waves in a *shallow* tank"
language = "en"
affiliations = ["University of Brest", "Ifremer"]
keywords = ["waves", "tanks"]
bibliography = ["references.bib"]
abstract = "We look at *waves*."

[[authors]]
name = "Ana Le Gall"
affiliations = [1, 2]
email = "ana@example.org"
corresponding = true

[[authors]]
name = "Ben O'Neil"
affiliations = [2]
+++

# Introduction {#sec:intro}

Deep **water** and 50% of *sand* & salt [@stokes1847, p. 3], as @airy1845 said.^[A note with $a_b$.]
See @fig:tank, @tab:runs, @eq:one and @sec:intro.

## Method {.unnumbered}

1. Weigh the sample.
    - on the small scale
    - twice

2. Heat it.

- Wait.

![The tank.](figures/tank.png){#fig:tank width=60%}

::: {#fig:views .subfigures}
![From the side](figures/tank.png){#fig:side}
![From above](figures/tank.png)

Two views.
:::

| Run | Depth |
|-----|------:|
| 1   | 0.4   |
| 2   | 0.6   |

: The runs. {#tab:runs}

```python
print("tide")
```

: How the tide is printed. {#lst:tide}

::: {#thm:stokes .theorem name="Stokes"}
Waves are steep.

They break.
:::

::: {.proof}
Look at them.
:::

> The sea is wide.

# Appendix one {.appendix}

The end, where $E = m c^2$.

$$ integral_0^oo e^(-x) dif x = 1 $$ {#eq:one}
"#;

/// The entries `PAPER` cites.
pub(super) const REFERENCES: &str =
    "@article{stokes1847, author={Stokes, G. G.}, title={On the theory of oscillatory waves}, \
     journal={Trans. Camb. Phil. Soc.}, year={1847}}\n\
     @book{airy1845, author={Airy, G. B.}, title={Tides and waves}, publisher={Fellowes}, year={1845}}\n";

/// Reads a document from its file format.
pub(super) fn read(text: &str) -> Document {
    decker_doc::format::read(text, &BTreeSet::new()).expect("a document")
}

/// A folder with what `PAPER` names: its picture and its bibliography.
pub(super) fn folder() -> tempfile::TempDir {
    let place = tempfile::tempdir().expect("a folder");
    std::fs::create_dir_all(place.path().join("figures")).expect("made");
    std::fs::write(place.path().join("figures/tank.png"), PICTURE).expect("written");
    std::fs::write(place.path().join("references.bib"), REFERENCES).expect("written");
    place
}

/// The parts of a Word file, by name.
pub(crate) fn parts(bytes: &[u8]) -> HashMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("a zip archive");
    let mut parts = HashMap::new();
    for rank in 0..archive.len() {
        let mut file = archive.by_index(rank).expect("a part");
        let mut content = Vec::new();
        file.read_to_end(&mut content).expect("read");
        parts.insert(file.name().to_string(), content);
    }
    parts
}

/// A document written in a folder with its files, and its parts.
pub(crate) fn exported(text: &str) -> (Written, HashMap<String, Vec<u8>>) {
    let place = folder();
    let written = write(&Printed::of(&read(text)), place.path()).expect("written");
    let parts = parts(&written.bytes);
    (written, parts)
}

/// The text of a part.
pub(crate) fn part(parts: &HashMap<String, Vec<u8>>, name: &str) -> String {
    String::from_utf8(parts.get(name).cloned().unwrap_or_default()).expect("UTF-8")
}

/// The body of a document written alone.
pub(crate) fn body(text: &str) -> String {
    let (_, parts) = exported(text);
    part(&parts, "word/document.xml")
}

#[test]
fn the_package_has_its_parts_and_each_is_well_formed() {
    let (written, parts) = exported(PAPER);
    assert!(written.diagnostics.is_empty(), "{:?}", written.diagnostics);
    for name in [
        "[Content_Types].xml",
        "_rels/.rels",
        "docProps/core.xml",
        "word/document.xml",
        "word/styles.xml",
        "word/numbering.xml",
        "word/settings.xml",
        "word/footnotes.xml",
        "word/endnotes.xml",
        "word/_rels/document.xml.rels",
        "word/footer1.xml",
        "word/media/image1.png",
        "customXml/item1.xml",
        "customXml/itemProps1.xml",
        "customXml/_rels/item1.xml.rels",
    ] {
        assert!(parts.contains_key(name), "{name} is missing");
    }
    assert_eq!(parts.len(), 15, "{:?}", parts.keys());
    for (name, content) in &parts {
        if name.ends_with(".xml") || name.ends_with(".rels") {
            let text = std::str::from_utf8(content).expect("UTF-8");
            if let Err(error) = roxmltree::Document::parse(text) {
                panic!("{name} is not well formed: {error}\n{text}");
            }
        }
    }
    let types = part(&parts, "[Content_Types].xml");
    assert!(types.contains("<Default Extension=\"png\" ContentType=\"image/png\"/>"), "{types}");
    assert!(part(&parts, "word/_rels/document.xml.rels").contains("Target=\"media/image1.png\""));
}

#[test]
fn an_empty_document_is_a_whole_file() {
    let written = write(&Printed::of(&Document::new()), Path::new(".")).expect("written");
    let parts = parts(&written.bytes);
    let document = part(&parts, "word/document.xml");
    assert!(document.contains("<w:body><w:sectPr>"), "{document}");
    assert!(written.diagnostics.is_empty());
}

#[test]
fn libreoffice_opens_the_file_and_makes_a_pdf_of_it() {
    // The machines without LibreOffice check the rest only.
    let program = ["soffice", "libreoffice"]
        .into_iter()
        .find(|program| Command::new(program).arg("--version").output().is_ok_and(|output| output.status.success()));
    let Some(program) = program else { return };
    let place = folder();
    let out = place.path().join("out");
    let file = out.join("paper.docx");
    let diagnostics = export(&Printed::of(&read(PAPER)), place.path(), &file).expect("exported");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    // A profile of its own, so that a LibreOffice already open does not take the work.
    let profile = format!("-env:UserInstallation=file://{}", place.path().join("profile").display());
    let output = Command::new(program)
        .args([profile.as_str(), "--headless", "--convert-to", "pdf", "--outdir"])
        .arg(&out)
        .arg(&file)
        .output()
        .expect("LibreOffice runs");
    let pdf = out.join("paper.pdf");
    assert!(output.status.success() && pdf.exists(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(std::fs::metadata(&pdf).map(|meta| meta.len()).unwrap_or(0) > 1000);
}
