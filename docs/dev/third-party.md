# Third-party notices of the Kit

What the Kit carries that is not its own code is listed here. The installer carries
`THIRD-PARTY-NOTICES.txt`, the license texts themselves, written at each build by
`kit/installer/third-party-notices.mjs` (see "Notices in the installer" below); the root
`THIRD-PARTY.md` of the first version is gone with it.

## Checking the Rust dependencies

`cargo deny check licenses sources bans advisories`, from `kit/`, with `kit/deny.toml`
(cargo-deny 0.18 or newer: `cargo install cargo-deny --locked`, or the binary of its GitHub
release). On 22 December all four pass:

- **Licenses**: every crate linked into the programs (about 530 for Linux) is under MIT,
  Apache-2.0 (with or without the LLVM exception), BSD-2/3-Clause, Zlib, BSL-1.0, CC0-1.0,
  MIT-0, 0BSD, Unlicense, Unicode-3.0 or MPL-2.0. MPL-2.0 (spellbook, cssparser, selectors,
  dtoa-short, option-ext) is per file: the files are unmodified, their source is on
  crates.io. r-efi offers LGPL-2.1-or-later beside MIT and Apache-2.0; MIT/Apache-2.0 is
  taken. No GPL license is allowed.
- **Sources**: crates.io only, no git dependency.
- **Bans**: the Kit's crates are marked `publish = false` (the workspace's
  `[workspace.package]`), so that their path dependencies are not counted as wildcards.
  Several versions of some crates (through Typst and Tauri) are allowed.
- **Advisories**: `yaml-rust` (unmaintained, RUSTSEC-2024-0320) was replaced by its
  maintained fork `yaml-rust2` 0.10 (MIT OR Apache-2.0) in `decker-convert`; serde moved
  from a yanked 1.0.229 to 1.0.230. The rest is listed in `deny.toml` with why it does not
  apply: six findings of `zip` 2 are about extracting to the disk, the stream reader and AES
  entries, none of which decker uses (entries are read into memory by name, the crate is
  built without AES); three of `git2` 0.20 are about `Remote::list`, blame and binary diff
  data, never called; two of `quick-xml` 0.38 (through hayagriva's CSL styles) are about
  crafted XML, read only from the styles carried or chosen by the person, and the version
  is fixed by hayagriva.

The crate `interprocess` 2.4 (0BSD or Apache-2.0; with `recvmsg` and `widestring` on Windows)
is the local connection of `decker mcp` with the apps; it brings no network code.

The crate `serde_ignored` 0.1 (MIT or Apache-2.0) notes the fields of `presentation.toml` that decker does not know, and
still says the line of a value that cannot be read.

On Windows, `win32job` 2 (MIT or Apache-2.0) ends a command when the small `decker.exe` that started it is ended: a
wrapper of the system's functions that needs no `unsafe` in decker.

`decker-typeset` names three crates that Typst already brought: `typst-eval` and `typst-layout`
(Apache-2.0), to run the layout from the numbers of the run before, and `rayon` (MIT or Apache-2.0),
to typeset one paragraph while the whole document takes the other threads.

Linked C code that is not a crate's own: libgit2 (`libgit2-sys`, built from its sources,
GPL-2.0 with the linking exception, which allows linking it into a program under any
license; its `COPYING` is in the notices) and zlib (zlib license). On Linux git's HTTPS goes
through the system's OpenSSL, linked dynamically, not carried.

## Fonts

No font of the computer is carried: `fontdb` (MIT, already part of Typst) finds one for the letters decker's own do not
have (`decker-typeset/src/borrowed.rs`).

Built into the program by the `typst-assets` crate (`fonts` feature, the fonts of Typst
itself), unmodified, with its `NOTICE` (in the notices file):

| Font | License |
| --- | --- |
| Libertinus Serif (six styles) | SIL Open Font License 1.1 |
| New Computer Modern 10 and New Computer Modern Math | GUST Font License 1.0 |
| DejaVu Sans Mono (four styles) | Bitstream Vera license, DejaVu changes in the public domain |

Added by decker for slides, for Arabic and for the files of Office, in `kit/crates/decker-typeset/fonts/`, unmodified, each with its
license beside it (`OFL.txt`, in the notices file):

| Font | License | From |
| --- | --- | --- |
| Fira Sans 4.203: regular, italic, semibold, semibold italic, bold, bold italic | SIL Open Font License 1.1 | `github.com/google/fonts`, `ofl/firasans` (22 December 2026) |
| Fira Math 0.3.4 | SIL Open Font License 1.1 | the release `v0.3.4` of `github.com/firamath/firamath` |
| Noto Naskh Arabic: regular, bold | SIL Open Font License 1.1 | `github.com/notofonts/notofonts.github.io`, `fonts/NotoNaskhArabic/unhinted/ttf` (31 December 2026) |
| Carlito: regular, italic, bold, bold italic | SIL Open Font License 1.1 | `github.com/google/fonts`, `ofl/carlito` (31 December 2026); `github.com/googlefonts/carlito` has only its sources, made from these files |
| Liberation Sans 2.1.5: regular, italic, bold, bold italic | SIL Open Font License 1.1 | the package `fonts-liberation` 1:2.1.5-3 of Ubuntu (31 December 2026); the license is that of `github.com/liberationfonts/liberation-fonts` |

They are 7.8 MB in the program and 2.2 MB of the installer. Of Fira Sans, the regular
and the italic are for the words, the semibold for titles (the bold is very black in that size),
the bold for what is stressed among the words. Fira Mono was looked at and left out: DejaVu Sans
Mono has letters of nearly the same height as Fira Sans, and code reads well beside it. Of
the formulas, Fira Math draws the Latin and Greek letters, the operators, roots, brackets and accents; it has
no script or Fraktur letters and few rare relations. Those come from New Computer Modern Math one by one, and so does
the nu, which in Fira Math cannot be told from a v (`template/slides.typ`, `math-faces`). Noto Naskh Arabic prints the Arabic of a text whatever its font is; it was preferred to Amiri, four times
heavier and less clear on a slide. The letters of Carlito are as wide as those of Calibri, and those of Liberation Sans as
those of Arial: they are used only for a text that names one of these, and no other text takes a letter from them.

## JavaScript in the windows

The pages of the apps are compiled by Vite; what they carry from npm, all under MIT
(the Tauri ones MIT OR Apache-2.0): CodeMirror 6 (`codemirror`, `@codemirror/*`,
`@lezer/*`, `@marijn/find-cluster-break`, `crelt`, `style-mod`, `w3c-keyname`) for the
source editor, Tauri's `@tauri-apps/api`, `plugin-dialog` and `plugin-clipboard-manager`,
and Svelte's runtime (`svelte`, with `clsx`, `esm-env`, `devalue`). The notices script lists
them from `kit/apps/package-lock.json` (what is not marked as a tool of the build, plus
Svelte's runtime) with the license file of each. Four of the packages of CodeMirror's family are
named in `ui/package.json`: `@codemirror/language` and `@lezer/highlight` because the colors of
the source editor use them, `@codemirror/state` and `@codemirror/view` because the line that
follows the cursor does; they were in the bundle before.

The icons of the apps (`kit/apps/ui/src/icons/`) are drawn in this repository, under its own
license: none comes from a set.

## Used by the tests only

Nothing of these is in the programs, so the notices of the installer do not name them.

- `proptest` 1 (MIT OR Apache-2.0): makes up documents, edits and broken files for the
  tests that say what must hold for all of them.
- `@vitest/coverage-v8` (MIT) and `@jridgewell/trace-mapping` (MIT): which lines of the front
  ends the unit tests and the browser tests run ([Building](building.md)).

## Notices in the installer

`kit/installer/third-party-notices.mjs` (plain Node, run by `build.mjs` after the programs
are built, or alone: `node kit/installer/third-party-notices.mjs [file]`) writes
`THIRD-PARTY-NOTICES.txt`, installed beside `LICENSE-MIT` and `LICENSE-APACHE` on the three
systems. It lists, for the platform being built: the crates linked into the program
(`cargo metadata --filter-platform`, normal dependencies only) with their license
expressions and the license, notice and copyright files of their packages (and libgit2's
and zlib's); the Typst packages; the dictionaries; the npm packages above. A text carried by
several is written once with their names. About 1 MB of text for Linux. A script was chosen
over cargo-about: no tool to install, the same on the three systems, and it also covers
what Cargo does not know of.

## Typst packages

Embedded in the program by `kit/crates/decker-typeset/build.rs` from
`kit/crates/decker-typeset/packages/preview/`, unmodified, as the Typst source files the
registry publishes with their license files. They are read by the embedded Typst engine at
run time and can be replaced by other versions of the same files; nothing of decker is
derived from them, so the LGPL applies to the packages alone.

| Package | License | Where |
| --- | --- | --- |
| CeTZ 0.5.2 (with its `cetz_core.wasm` plugin) | LGPL-3.0-or-later | `packages/preview/cetz/0.5.2/` |
| cetz-plot 0.1.4 | LGPL-3.0-or-later | `packages/preview/cetz-plot/0.1.4/` |
| oxifmt 1.0.0 (imported by CeTZ) | MIT OR Apache-2.0 | `packages/preview/oxifmt/1.0.0/` |

Size: about 1.2 MB of sources, of which the plugin is 0.1 MB, carried in the program.

## Spelling dictionaries

Built into the program by `kit/crates/decker-spell` with `include_str!`, unmodified, copied
from the first version of decker, each with its license file beside it. They
are Hunspell files read by `spellbook` (MPL-2.0, a Rust dependency).

| Dictionary | License | Where |
| --- | --- | --- |
| English (US), `en_US`, from SCOWL (2020.12.07) | SCOWL's own permissive license (copyright notice and permission to use, copy, modify and distribute, in the file) | `dictionaries/en/` (`LICENSE`) |
| English (UK, "-ise"), `en_GB`, SCOWL's `en_GB-ise` 2020.12.07 | the same license | `dictionaries/en/` (`README_en_GB-ise.txt`) |
| English (UK, Oxford "-ize"), `en_GB-oxendict`, SCOWL's `en_GB-ize` 2020.12.07 | the same license | `dictionaries/en/` (`README_en_GB-ize.txt`) |
| English (Canada), `en_CA`, SCOWL 2020.12.07 | the same license | `dictionaries/en/` (`README_en_CA.txt`) |
| English (Australia), `en_AU`, SCOWL 2020.12.07 | the same license | `dictionaries/en/` (`README_en_AU.txt`) |
| French, Grammalecte 7.5 | MPL-2.0 | `dictionaries/fr/` |

The four English dictionaries added on 22 December come, unmodified (the `.aff` and `.dic`
renamed to the names decker looks for), from SCOWL's official Hunspell archives of release
2020.12.07 on SourceForge (`sourceforge.net/projects/wordlist/files/speller/2020.12.07/`:
`hunspell-en_GB-ise-…`, `hunspell-en_GB-ize-…`, `hunspell-en_CA-…`, `hunspell-en_AU-…zip`,
SHA-256 `2ced4b2e…`, `869b749e…`, `ff6b91e4…`, `dc20557c…`), the same release as the US one
(whose `.dic` in that archive is byte for byte the one already carried). The license of each
is the README of its archive, kept beside it: the same SCOWL and Ispell/WordNet notices as the
US one's `LICENSE`.

Size: about 4.3 MB of text compiled into the program (each English dictionary about 550 KB,
the French one about 1.5 MB); the English ones zip to about 200 KB each in an installer. A
dictionary is read only when a text in its language is first checked.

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

## Papers and DOIs (`decker-papers`)

The text of a PDF attached to an entry is read with `hayro-interpret` 0.6 (Apache-2.0 or MIT,
pure Rust). It is a second version beside the 0.4 of decker Talk: only 0.6 gives the letter a
glyph stands for, and 0.7 needs a newer compiler than the one the kit is built with.

"Look up DOI" is the one thing in decker that asks a service of the internet (sharing a document
talks to the git address the person gives, through libgit2). It is made with `ureq` 3
(MIT or Apache-2.0), `rustls` 0.23 (Apache-2.0, ISC or MIT) over `ring` 0.17 (Apache-2.0 and
ISC), and the certificates of the system (`rustls-native-certs`, Apache-2.0, ISC or MIT). The
reasons: no OpenSSL to carry, nothing in C++, no CMake, and `ring` comes with its assembly for
Windows GNU, MSVC, macOS and Linux. The ISC license is the two-clause BSD license in fewer
words; `deny.toml` lists it for these crates.

## Packaging tools (not carried, needed to build the installer)

Nothing of these is in the installer or in the repository; they are programs the build runs
(`kit/installer/`, see [the installer](installer.md)).

| Tool | Used for | License | How to get it |
| --- | --- | --- | --- |
| `dpkg-deb` | the Linux `.deb` | GPL-2.0-or-later | on every Debian-family system |
| NSIS 3 (`makensis`) | the Windows installer | zlib/libpng license | `winget install NSIS.NSIS`, or nsis.sourceforge.io; the copy Tauri's bundler downloads to `%LOCALAPPDATA%\tauri\NSIS` is also found |
| `hdiutil`, `codesign` | the macOS disk image and its ad hoc signature | part of macOS | already there |

## Crates of the single-file documents

`decker-container` reads and writes the `.dkw` and `.dks` files with the `zip` crate (MIT, already
used by `decker-convert` for Word and PowerPoint files) and checksums contents (as `decker-convert` does pictures) with `crc32fast`
(MIT or Apache-2.0, already pulled in by `zip`). It reads files cut short with `flate2` (MIT or
Apache-2.0, already there through `zip`). On Windows it asks the system for the number of a
file with `winapi-util` (Unlicense or MIT, already there through `walkdir`). Nothing is copied into the source.

## The signs of Wingdings and Symbol

`kit/crates/decker-convert/src/symbol_fonts.rs` says which character each letter of Symbol, Wingdings, Wingdings 2 and
Wingdings 3 shows. The table is copied from `dingbat-to-unicode` 1.0.2 (npm, BSD-2-Clause, whose text is beside it in
`symbol_fonts.LICENSE` and goes in the notices of the installer), except some arrows, circles and squares that
few fonts draw: the usual ones are given.

## Letters without their accents

The label suggested for a heading or a figure, and the name of the file of a chapter, are made of its
words without accents ("Énergie" gives `energie`): `decker-doc` takes them off with
`unicode-normalization` (MIT or Apache-2.0), already in the build through other crates. Nothing is copied into the source.
