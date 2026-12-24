# Problems of Typst that decker works around

One section for each: what happens, the smallest source that shows it, what decker does, and when
the workaround can go. Nothing here was reported upstream unless the section says so.

## Tags for some of the pages: a crash

**Typst 0.14.2, the library `typst-pdf`.** Writing a PDF with tags (`PdfOptions { tagged: true, … }`)
and a list of pages (`page_ranges: Some(…)`) at once can stop the program:

```text
panicked at typst-pdf-0.14.2/src/tags/tree/mod.rs:602:33:
index out of bounds: the len is 4 but the index is 4294967295
```

The smallest source, of which only page 2 is written:

```typst
One.
#pagebreak()
$x$
```

```rust
let options = PdfOptions {
    tagged: true,
    page_ranges: Some(PageRanges::new(vec![NonZeroUsize::new(2)..=NonZeroUsize::new(2)])),
    ..PdfOptions::default()
};
typst_pdf::pdf(&document, &options); // panics
```

It does not take a formula: a list (`- a`) on page 2 does it, and so does one block that goes over
several pages. Page 1 alone is written well, and a page 2 of plain text too.

The `typst` command never meets it: there, `--pages` implies `--no-pdf-tags`, with a warning. Only
a program that calls the library can.

**Upstream it is settled.** In 0.15.1 the library refuses the two together ("cannot enable tagged
PDF and export a page range") instead of crashing, so there is nothing left to report.

**What decker does.** It leaves the tags out when only some of the pages are written, and refuses a standard that needs them
(`Compiled::pdf_as` in `kit/crates/decker-typeset/src/output.rs`; [PDF](architecture/pdf.md)). This
stays right with a newer Typst, which has no tags for a part of a document either.

## A volume that is not a whole number is not printed

**Typst 0.14.2, the library `hayagriva` 0.9.1.** `volume = {B269}`, `{12--13}` or `{IV-1/W1}` in a BibTeX file is left out
of the list of entries, and nothing says so: only a whole number is taken from the field.

**Upstream it is settled.** `hayagriva` 0.10 takes the field as it is (its issue 463).

**What decker does.** The problem `bibliography.volume` names the entries (`BibSource::volumes_not_printed` in
`kit/crates/decker-science/src/bib/typst.rs`). Word, PowerPoint and LaTeX print the volume. When Typst comes with that
version, the problem and the function go.
