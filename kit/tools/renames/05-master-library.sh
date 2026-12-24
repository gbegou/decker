#!/usr/bin/env bash
# Calls the person's own `.bib` or notations file, shared by all their documents, a *library*
# in the code too, not a "master": the wire's `LibraryKind`, the file `library_file.rs`.
#
# Run it from the root of the repository: `bash kit/tools/renames/05-master-library.sh`. Running it
# again changes nothing.
#
# "Master" stays where it is PowerPoint's slide master, a master's thesis, or git's branch.
set -euo pipefail
[ -d kit/crates ] || { echo "Run this from the root of the repository." >&2; exit 1; }

# Moves a file, unless it was moved before.
move() { if [ -f "$1" ]; then git mv "$1" "$2"; fi; }
move kit/crates/decker-session/src/master.rs kit/crates/decker-session/src/library_file.rs

git ls-files --cached --others --exclude-standard -- kit docs |
  grep -E '\.(rs|ts|svelte|mjs|py|md|toml|txt)$' |
  grep -vE '/wire/|/_wire/|/packages/preview/|/dictionaries/|/fonts/|LICENSE|docs/dev/(history\.md|wording\.md|glossary\.md|parity\.md|audits/)|docs/design/|kit/tools/|pptx|decker-slides/src/theme\.rs|decker-history/|from_docx/bibliography\.rs|decker-science/src/bib/mod\.rs|bibEntries\.ts|architecture/(formats|stage)\.md|words/(bibliography|rules)' |
  while read -r file; do if [ -f "$file" ]; then echo "$file"; fi; done |
  { xargs grep -lE '\b[Mm]aster(Kind|Text)?\b' || true; } |
  xargs -r perl kit/tools/renames/05-master-library.pl

echo "Now, in kit/: cargo fmt --all && cargo run -q -p decker-host --example wire && python3 python/tools/wire.py"
