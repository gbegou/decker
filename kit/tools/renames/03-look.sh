#!/usr/bin/env bash
# Says what "look" meant, with the glossary's words: the *style* of a text or an element, the
# *formatting* of slides brought from another presentation (as its window says), the
# *appearance* of an element at an instant of a talk.
#
# Run it from the root of the repository: `bash kit/tools/renames/03-look.sh`. Running it again
# changes nothing.
#
# The verb stays ("looks at the file", "look up a DOI", `Call::Look`: which pages are looked at),
# and so do the look of the programs themselves (`kit/apps/looks`, `design-system.md`) and the
# names of the kept old files (`tests/files/2026-12/look.dkl`).
set -euo pipefail
[ -d kit/crates ] || { echo "Run this from the root of the repository." >&2; exit 1; }

# Moves a file, unless it was moved before.
move() { if [ -f "$1" ]; then git mv "$1" "$2"; fi; }
move kit/crates/decker-slides/tests/looks.rs kit/crates/decker-slides/tests/appearance.rs

# What others wrote, the generated wire, the history and the audits are left out.
git ls-files --cached --others --exclude-standard -- kit docs README.md .github |
  grep -E '\.(rs|ts|svelte|mjs|js|py|md|toml|json|typ|css|html|sh)$' |
  grep -vE '/wire/|/_wire/|/packages/preview/|/dictionaries/|/fonts/|LICENSE|package-lock|docs/dev/(history\.md|wording\.md|glossary\.md|parity\.md|audits/)|docs/design/|kit/tools/renames/|kit/apps/looks/|kit/apps/words/' |
  while read -r file; do if [ -f "$file" ]; then echo "$file"; fi; done |
  { xargs grep -liE 'look' || true; } |
  xargs -r perl kit/tools/renames/03-look.pl

echo "Now, in kit/: cargo fmt --all && cargo run -q -p decker-host --example wire && python3 python/tools/wire.py"
