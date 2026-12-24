#!/usr/bin/env bash
# Says *rotate*, *flip* and *distribute* for elements of a slide, as the menus and PowerPoint do,
# not "turn", "mirror" and "spread": names, the wire's command `Flip`, Python's `rotation=`.
#
# Run it from the root of the repository: `bash kit/tools/renames/04-turn.sh`. Running it again
# changes nothing.
#
# Only the files about slides are read. "Turn" stays where it is another verb: one thing turned
# into another, a setting turned on, someone's turn, the next slide, a page turned sideways.
set -euo pipefail
[ -d kit/crates ] || { echo "Run this from the root of the repository." >&2; exit 1; }

git ls-files --cached --others --exclude-standard -- kit docs |
  grep -E '\.(rs|ts|svelte|mjs|py|md|typ)$' |
  grep -vE '/wire/|/_wire/|/packages/preview/|docs/dev/(history\.md|wording\.md|glossary\.md|parity\.md|audits/)|docs/design/|kit/tools/' |
  grep -E 'apps/stage/(src/arrangeCommands\.ts|e2e/(commands|stage|inserts)\.test\.mjs)|apps/talk/e2e/builds|ui/src/parts/slides/|ui/src/slides/|ui/src/words/inspect\.ts|_pptx/|/pptx/|crates/decker-slides/|decker-typeset/src/(slides/|geometry/read\.rs)|template/slides\.typ|decker-session/(src/slides/|tests/slide_)|decker-host/src/messages/call\.rs|manual/src/stage/arranging\.md|architecture/(stage|talk)\.md|kit/python/' |
  while read -r file; do if [ -f "$file" ]; then echo "$file"; fi; done |
  { xargs grep -liE 'turn(s|ed|ing)?\b|mirror|spread' || true; } |
  xargs -r perl kit/tools/renames/04-turn.pl

echo "Now, in kit/: cargo fmt --all && cargo run -q -p decker-host --example wire && python3 python/tools/wire.py"
