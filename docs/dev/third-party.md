# Third-party notices of the Kit

The Kit has no notices file of its own yet; the root `THIRD-PARTY.md` belongs to the old
code. What the Kit carries that is not its own code is listed here.

## Typst packages

Embedded in the program by `kit/crates/decker-typeset/build.rs` from
`kit/crates/decker-typeset/packages/preview/`, unmodified, as the Typst source files the
registry publishes with their licence files. They are read by the embedded Typst engine at
run time and can be replaced by other versions of the same files; nothing of decker is
derived from them, so the LGPL applies to the packages alone.

| Package | Licence | Where |
| --- | --- | --- |
| CeTZ 0.5.2 (with its `cetz_core.wasm` plugin) | LGPL-3.0-or-later | `packages/preview/cetz/0.5.2/` |
| cetz-plot 0.1.4 | LGPL-3.0-or-later | `packages/preview/cetz-plot/0.1.4/` |
| oxifmt 1.0.0 (imported by CeTZ) | MIT OR Apache-2.0 | `packages/preview/oxifmt/1.0.0/` |

Size: about 1.2 MB of sources, of which the plugin is 0.1 MB, carried in the program.

## Spelling dictionaries

Built into the program by `kit/crates/decker-spell` with `include_str!`, unmodified, copied
from the old `crates/deck-spell/dictionaries`, each with its licence file beside it. They
are Hunspell files read by `spellbook` (MPL-2.0, a Rust dependency).

| Dictionary | Licence | Where |
| --- | --- | --- |
| English (US), `en_US`, from SCOWL (2020.12.07) | SCOWL's own permissive licence (copyright notice and permission to use, copy, modify and distribute, in the file) | `dictionaries/en/` |
| French, Grammalecte 7.5 | MPL-2.0 | `dictionaries/fr/` |

Size: about 2 MB of text, compiled into the program. **English (GB)** is not there yet:
no `en_GB` dictionary is in the repository and decker never downloads one. A British
dictionary (SCOWL's `en_GB-ise`, same licence as the US one) goes to
`dictionaries/en/`, with a line in `builtin.rs` and one here; until then `en-GB` is
checked with the US dictionary.


## HTML parser

The HTML of the clipboard (Word, browsers) is read by `decker-convert` with `dom_query`
0.30 (MIT), which builds the tree with `html5ever` (MIT OR Apache-2.0), the HTML5 parser of
the Servo project. Both were already in the build through Tauri; the kit now depends on
`dom_query` itself, without its `markdown` feature. Nothing is carried in the repository.

## PDF pages (decker Talk)

decker Talk presents a PDF made elsewhere by drawing its pages as SVG in the host
(`decker-typeset/src/pdf_pages.rs`) with `hayro` 0.4, `hayro-syntax` 0.4 and `hayro-svg` 0.2
(Apache-2.0), with `kurbo` 0.12 (MIT OR Apache-2.0) for the geometry. All pure Rust, and
already in the build as Typst's PDF reader; their fonts and CMaps are inside the crates, so
nothing is fetched. Nothing is carried in the repository.

The test PDFs of `kit/apps/talk/e2e/pdf/` are made here, with their sources beside them
(Beamer with pdflatex; a PowerPoint deck written by python-pptx and exported by LibreOffice).

## Packaging tools (not carried, needed to build the installer)

Nothing of these is in the installer or in the repository; they are programs the build runs
(`kit/installer/`, see `building.md`, "The installer").

| Tool | Used for | Licence | How to get it |
| --- | --- | --- | --- |
| `dpkg-deb` | the Linux `.deb` | GPL-2.0-or-later | on every Debian-family system |
| NSIS 3 (`makensis`) | the Windows installer | zlib/libpng licence | `winget install NSIS.NSIS`, or nsis.sourceforge.io; the copy Tauri's bundler downloads to `%LOCALAPPDATA%\tauri\NSIS` is also found |
| `hdiutil`, `codesign` | the macOS disk image and its ad hoc signature | part of macOS | already there |

## Crates of the single-file documents

`decker-container` reads and writes the `.dkw` and `.dks` files with the `zip` crate (MIT, already
used by `decker-convert` for Word and PowerPoint files) and checksums contents with `crc32fast`
(MIT or Apache-2.0, already pulled in by `zip`). Nothing is copied into the source.
