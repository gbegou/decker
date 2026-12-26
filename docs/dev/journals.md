# Add a journal

A journal is **one record**, a TOML file under `kit/crates/decker-layout/journals/`. Both
directions of LaTeX read it:

- the **importer** (`decker-convert/src/from_latex/front.rs`), when a document names the
  journal's class: the document takes the journal's page, keeps the class for the export,
  and its title block is read with the journal's commands (`\ead`, `\institute`…);
- the **export** (`decker-convert/src/latex/title.rs` and `preamble.rs`), when the layout
  names the class (`[layout.output.latex_class]`): the title block is written with the
  journal's commands, the packages the class loads itself are not loaded again, and the
  entries are listed in the journal's BibTeX style.

The record is described in `kit/crates/decker-layout/src/journal.rs`; this page is the
recipe. The records that exist are a good model: `revtex-aps.toml` (each author followed
by their institutions), `elsarticle.toml` (institutions numbered and listed),
`llncs.toml` (institutions in one command, keywords inside the abstract).

## The steps

1. **Its page.** The record names a base layout (`base = "…"`), which gives the page,
   the type and the columns. If none of the bases is close (`decker-layout/layouts/`),
   add one first: see "Add a base layout" in the [recipes](recipes.md). A page that is
   approximate is fine: the LaTeX export uses the class itself.
2. **The record.** `kit/crates/decker-layout/journals/my-journal.toml`, starting from the
   record whose title block is closest (see below). Write only what differs from
   `article`: every field left out takes `article`'s value.
3. **Its line.** `kit/crates/decker-layout/src/journal.rs`: one line in `FILES` (and its
   count). A test fails if a file of the folder is not listed.
4. **Tests.**
   - In `kit/crates/decker-convert/src/latex/journal_tests.rs`: a test of the title block
     written (`tex_for("my-class", &[…])` and the lines expected), and a call to
     `typesets("my-class", &[…])` in one of the `latex_typesets_…` tests. That one runs
     pdflatex, BibTeX and makeindex on a whole paper when the class is installed (`kpsewhich
     my-class.cls` says whether it is) and is skipped otherwise.
   - If the importer must read new commands: a test at the bottom of
     `kit/crates/decker-convert/src/from_latex/front.rs`.
   - If options choose the record (`when`): a line in the test
     `a_class_is_found_with_the_options_that_matter` of `journal.rs`.
5. Run `cargo test -p decker-layout -p decker-convert` in `kit/`.

Nothing else: no code changes for a journal whose title block fits one of the three forms.

## The record

```toml
# What the journal is, and what its title block looks like.
name = "My Journal"              # as a person says it
base = "Two-column article"      # the base layout of its page

[latex]
classes = ["myjournal"]          # the names of its class
when = []                        # options that choose this record (see below)
one_column = ["onecolumn"]       # options that set one column…
two_columns = ["twocolumn"]      # …or two, on import
pages = { small = "My Small" }   # options that choose another base layout (a page)
not_loaded = ["natbib"]          # packages the class loads itself, or clashes with
                                 # (without `subcaption`, panels are lettered by hand)
                                 # the line of a package, when the usual one clashes with the class
loads_babel = true               # the class loads babel: the languages are said before it
package_lines = { acro = '\usepackage{acro}\acsetup{patch/longtable=false}' }
defines = ["theorem"]            # environments the class already defines
bare_headings = 2                # a class that numbers no heading, and has neither starred ones nor an
                                 # appendix: how many levels it has
preamble = '\newcommand{\x}{}'     # lines after the packages, for what they expect of the class

[title_block]
form = "listed"                  # "article", "each" or "listed"
title_note = '\thanks{#1}'       # a footnote of the title, in it (#1 its text, #2 its number); empty for none
title_note_text = ''             # …or on a line of its own after the title
author = '#1#2#3'                # the templates: see below
mark = '\inst{#1}'
# …

[reading]
affiliation = ["institute"]      # commands that name an institution
email = ["email"]                # …an e-mail address
keywords = ["keywords"]          # …the keywords
marks = ["inst"]                 # commands beside a name that are not part of it
signatures = { inst = "m" }      # the arguments of the class's own commands

[bibliography]
style = "ieee"                   # the citation style on screen (a name Typst knows)
latex = "myjournal"              # the BibTeX style; empty when the class chooses
natbib = "numbers"               # natbib's options, when the export loads it
nameless = true                  # the BibTeX style does not tell natbib the names and the years
                                 # (it prints "(author?)" for \citet): the export writes the names
```

Write the templates as TOML *literal* strings, between single quotes (`'\inst{#1}'`, or
`'''…'''` over several lines): a backslash is then a backslash.

`epl2` was tried with the journal's class, which is in no TeX distribution. Its BibTeX style, `eplbib`, was not at
hand: the export names it, as the journal's template does, and nobody has seen the entries it writes.

### The class, and its options

A record is found by the name of the class and, among the records of one class, by its
options: the record whose `when` options are all given, and the most of them, wins; the
one with no `when` is the class's usual record. `revtex-prl.toml` is chosen by
`\documentclass[aps,prl]{revtex4-2}`, `revtex-aps.toml` by any other REVTeX document.

A journal that is a package loaded by `article` (JHEP's `jheppub`) says so with
`package = "jheppub"`; it is found by its package only. The importer keeps
`\usepackage{jheppub}` in the preamble of the layout's class, where the export finds it.

### The title block

The export writes, after `\begin{document}`: `begin`, the title, the authors and their
institutions, the date, `end`, `maketitle`, then the abstract and the keywords (or the
abstract and the keywords before `end` and `maketitle` when `abstract_first` is true). A
template left empty is not written.

The **form** says how authors and institutions are put together:

| Form | Authors and institutions | Journals |
|---|---|---|
| `article` | LaTeX's own way, written by code: names joined by `\and`, raised numbers when there are several institutions, the institutions under the names | `article`, and every class no record names |
| `each` | each author (`author`), then each of their institutions (`affiliation`) | REVTeX, AASTeX, `amsart`, `acmart`, `IEEEtran` |
| `listed` | the authors marked with the numbers of their institutions (`mark`), then the institutions, listed once with their mark | `elsarticle`, `llncs`, `svjour3`, `aa`, `jfm`, `mnras`, `epl2`, JHEP |

The **templates** have holes `#1`, `#2`, `#3`, as LaTeX's own commands do:

| Template | `#1` | `#2` | `#3` |
|---|---|---|---|
| `title` | the title | | |
| `author` | the name | the mark (`mark` filled) | the address (`email` filled) |
| `mark` | the numbers, `1,2` | | |
| `email` | the address | | |
| `authors` | the authors, joined by `author_separator` | | |
| `affiliation` | the institution | its mark (`listed` only) | |
| `affiliations` | the institutions, joined by `affiliation_separator` | | |
| `people` | `authors` filled | `affiliations` filled | the names, for the top of the pages |
| `date` | the date | | |
| `abstract` | the abstract | the keywords, if `keywords_in_abstract` | |
| `keywords` | the keywords, joined by `keyword_separator` | | |

A line a template leaves empty in an author's entry (no e-mail address) is not written.
An empty `keywords` writes a line starting with the word "Keywords" in the document's
language.

### Reading

The importer reads `\title`, `\author`, `\date`, the abstract and the bibliography in
every class; the record says which commands mean an institution, an e-mail address and
keywords, and which commands beside a name are marks (`\inst{1}`) rather than part of it.
The LaTeX reader gives a command it does not know no argument: `signatures` tells it
those of the class's own commands, in the letters of `decker-tex` (`s` a star, `o` an
optional argument, `m` a mandatory one; `ead = "om"`).

The importer links authors and institutions by the marks: those of the command that `mark`
names (`\inst{1,2}`), or of the optional argument (`\author[a,b]{…}`). An institution
without a mark is that of the authors named together just before it.

A class or BibTeX style that LaTeX does not come with goes in the folder `latex/` of the
document: the export copies its files beside `main.tex`, and the importer puts there those
shipped with a paper.

## When the forms are not enough

If a journal's title block cannot be written with the three forms and their templates,
that is a change of design, not of data: add a variant to `AuthorsForm` in `journal.rs`
with its documentation, and the function that writes it in
`decker-convert/src/latex/title.rs` (`people` calls it). Then the next journal of that
kind is a file again.

## What has been compiled

The export of each journal is compiled with its own class by `kit/tests/outside/run.sh` when the class is there (the
job `outside` of the CI installs those of TeX Live). Two have **never been compiled**: `jfm.cls` (JFM) and
`svjour3.cls` (Springer journal). Neither is in TeX Live, and no repository of Cambridge or Springer Nature that holds
them was found, only personal copies. Their records follow the publishers' instructions. `aa.cls` (A&A) is not in the
CI either; it was compiled by hand. To check one: put the class where LaTeX finds it (`TEXINPUTS`) and run
`kit/tests/outside/run.sh latex`.

## What a record does not hold yet

- The names of figures and tables a journal prints (`Fig.`, `TABLE`) belong to its base
  layout (`[captions]`), not to the record.
- An author-year variant of the BibTeX style (`elsarticle-harv`), and the class options
  it needs.
- Word templates and the rules of submission (length, anonymity).
