#!/usr/bin/env bash
# Calls what a check, an import or an export has to say a *problem*, as the panel does, not a
# "remark": the panel `Problems.svelte`, the command `toggleProblems`, the wire's `problems`.
#
# Run it from the root of the repository: `bash kit/tools/renames/06-remark-problem.sh`. Running
# it again changes nothing.
#
# "Remark" stays where it is the kind of theorem. `Diagnostic` keeps its name: `Problem` is the
# mistake of one reader (LaTeX, notations, formulas), which becomes a `Diagnostic` with a place.
set -euo pipefail
[ -d kit/crates ] || { echo "Run this from the root of the repository." >&2; exit 1; }

# Moves a file, unless it was moved before.
move() { if [ -f "$1" ]; then git mv "$1" "$2"; fi; }
move kit/apps/ui/src/parts/Remarks.svelte kit/apps/ui/src/parts/Problems.svelte

git ls-files --cached --others --exclude-standard -- kit docs |
  grep -E '\.(rs|ts|svelte|mjs|py|md|toml|css|sh|case)$|/tests/arxiv/' |
  grep -vE '/wire/|/_wire/|/packages/preview/|/dictionaries/|/fonts/|LICENSE|docs/dev/(history\.md|wording\.md|glossary\.md|parity\.md|audits/)|docs/design/|kit/tools/|decker-layout/(words|journals)/|decker-tex/|apps/words/|words/rules|decker-session/tests/definitions\.rs' |
  while read -r file; do if [ -f "$file" ]; then echo "$file"; fi; done |
  { xargs grep -liE 'remark' || true; } |
  xargs -r perl kit/tools/renames/06-remark-problem.pl

echo "Now, in kit/: cargo fmt --all && cargo run -q -p decker-host --example wire && python3 python/tools/wire.py"
