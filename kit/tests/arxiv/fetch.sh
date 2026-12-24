#!/bin/bash
# Downloads the LaTeX sources of the papers of `baseline.tsv` from arXiv, into the folder
# given (default: `papers/` beside this script, which git ignores).
#
#   kit/tests/arxiv/fetch.sh [folder]
#
# arXiv asks robots to be gentle: one paper every few seconds.
set -e
here="$(cd "$(dirname "$0")" && pwd)"
out="${1:-$here/papers}"
mkdir -p "$out"
# The first column of the table, without its heading.
for paper in $(tail -n +2 "$here/baseline.tsv" | cut -f1); do
  [ -d "$out/$paper" ] && continue
  echo "$paper"
  mkdir -p "$out/$paper"
  curl --silent --show-error --location --fail --user-agent "decker-tests" \
    --output "$out/$paper.src" "https://arxiv.org/e-print/$paper"
  # A source is a tar archive of the files, or one gzipped .tex file. For a paper sent without its source
  # it is the PDF: the folder stays empty, and `run.sh` says that there is no LaTeX source.
  tar -xf "$out/$paper.src" -C "$out/$paper" 2>/dev/null \
    || gunzip -c "$out/$paper.src" > "$out/$paper/main.tex" 2>/dev/null \
    || rm -f "$out/$paper/main.tex"
  rm "$out/$paper.src"
  sleep 4
done
