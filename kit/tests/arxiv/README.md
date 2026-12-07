# The arXiv set

Fifty-five papers, the first thirty submitted to arXiv in January 2021 and the first
twenty-five of March 2021, taken as they come: every field, every class, every habit of
LaTeX. They are the regression run of the LaTeX importer: a change that helps one paper
must not break another.

The papers are not stored here (they belong to their authors): `fetch.sh` downloads their
sources from arXiv.

## The baseline

`baseline.tsv` records what the code the Kit replaces did with each paper, in December
2026. It is the bar the new importer has to reach (design, section 16, stage 7: "the arXiv
set passes at least as well as today").

| Column | Meaning |
|---|---|
| `paper` | The arXiv identifier |
| `typesets` | `yes` when the paper was imported and typeset to PDF; `no LaTeX source` when arXiv has only a PDF |
| `pages` | Pages of the PDF decker made |
| `pages of the original` | Pages of the authors' PDF; empty when it could not be had |
| `formulas not converted` | Formulas left as their LaTeX source |
| `commands not known` | Warnings about LaTeX commands the importer did not know |

In short: 52 of the 52 papers with a source typeset; 336 formulas in all were not
converted; of the 45 papers whose original could be compared, 32 came within a page (or a
tenth) of its length.

## Running it

The run itself is written with the importer, in stage 7. It will import and typeset each
paper, write the same table, and compare it with the baseline.
