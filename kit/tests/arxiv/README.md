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

```bash
kit/tests/arxiv/fetch.sh                      # once: downloads the sources into papers/
cargo build --release -p decker-cli           # from kit/
kit/tests/arxiv/run.sh                        # imports and typesets each paper
```

`run.sh` writes `results/results.tsv`, a table like the baseline (with one more column,
the errors the typesetter reported on the imported document), keeps each imported
document beside it with what was said about it (`<paper>.remarks`, `<paper>.errors`), and
prints the two tables in short, the baseline first.

The two tables do not count formulas the same way: the old converter either converted a
formula or left its LaTeX source, and the baseline counts those left. The Kit converts
what it can of every formula and remarks on each piece it could not, so its column counts
remarks (`formulas with a remark`), which is a harder measure.
