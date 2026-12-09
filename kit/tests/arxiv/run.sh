#!/bin/bash
# Imports and typesets each paper of the arXiv set with the Kit, writes what happened as
# a table like `baseline.tsv`, and compares the two.
#
#   kit/tests/arxiv/run.sh [papers] [results]
#
# `papers` is the folder `fetch.sh` filled (default: `papers/` beside this script);
# `results` is where the imported documents and `results.tsv` go (default: `results/`
# beside this script, which git ignores). Build the command first:
#
#   cargo build --release -p decker-cli
set -u
here="$(cd "$(dirname "$0")" && pwd)"
papers="${1:-$here/papers}"
results="${2:-$here/results}"
decker="${DECKER:-$here/../../target/release/decker}"
[ -x "$decker" ] || { echo "no $decker: run cargo build --release -p decker-cli" >&2; exit 1; }
mkdir -p "$results"
table="$results/results.tsv"
printf 'paper\ttypesets\tpages\tpages of the original\tformulas with a remark\tcommands not known\terrors when typesetting\n' > "$table"

# The count of the remarks whose kind starts with a prefix, in the tally of an import.
count() { awk -F'\t' -v prefix="$1" 'index($1, prefix) == 1 { sum += $2 } END { print sum + 0 }' "$2"; }

for paper in $(tail -n +2 "$here/baseline.tsv" | cut -f1); do
  folder="$papers/$paper"
  original="$(awk -F'\t' -v paper="$paper" '$1 == paper { print $4 }' "$here/baseline.tsv")"
  # The main file has `\documentclass` and `\begin{document}`; the largest when there
  # are several. `-print0`, `-Z` and `-0` carry names with spaces whole.
  main="$(find "$folder" -maxdepth 2 -name '*.tex' -print0 | xargs -0 -r grep -lZ '\\documentclass' \
    | xargs -0 -r grep -lZ '\\begin{document}' | xargs -0 -r ls -S | head -1)"
  if [ -z "$main" ]; then
    printf '%s\tno LaTeX source\t\t%s\t\t\t\n' "$paper" "$original" >> "$table"
    continue
  fi
  out="$results/$paper"
  rm -rf "$out"
  "$decker" import "$main" -o "$out" --tally > "$out.import" 2> "$out.remarks"
  formulas="$(count math. "$out.import")"
  commands="$(count latex.unknown-command "$out.import")"
  # A paper that makes the typesetter run away is given up after two minutes.
  timeout 120 "$decker" typeset "$out" > "$out.typeset" 2> "$out.errors"
  pages="$(sed -n 's/.*(\([0-9]*\) pages\{0,1\})$/\1/p' "$out.typeset")"
  errors="$(grep -c '^error' "$out.errors")"
  if [ -n "$pages" ]; then typesets=yes; else typesets=no; fi
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$paper" "$typesets" "$pages" "$original" "$formulas" "$commands" "$errors" >> "$table"
done

# The comparison: what the code the Kit replaces did, then what the Kit does.
summary() {
  awk -F'\t' 'NR > 1 && $2 != "no LaTeX source" {
      papers += 1
      if ($2 == "yes") typeset += 1
      formulas += $5; commands += $6
      if ($2 == "yes" && $4 != "") {
        compared += 1
        gap = $3 - $4; if (gap < 0) gap = -gap
        if (gap <= 1 || gap <= $4 / 10) near += 1
      }
    }
    END { printf "%d of %d typeset; %d formulas with a remark; %d commands not known; %d of %d within a page (or a tenth) of the original\n",
          typeset, papers, formulas, commands, near, compared }' "$1"
}
echo "before: $(summary "$here/baseline.tsv")"
echo "now:    $(summary "$table")"
echo "errors when typesetting, in all: $(awk -F'\t' 'NR > 1 { sum += $7 } END { print sum + 0 }' "$table")"
