#!/usr/bin/env bash
# Renames the "work" of a bibliography to "entry", in names, messages, files and prose.
#
# Run it from the root of the repository: `bash kit/tools/renames/01-work-entry.sh`. Running it
# again changes nothing. To replay it on a branch: merge or rebase up to the commit before the
# rename, run the script, and regenerate the wire (the last lines say how).
#
# "Work" stays where it is not an item of a bibliography: unsaved work, a program that works,
# and the publication itself, of which several entries can be records ("the same work").
set -euo pipefail
[ -d kit/crates ] || { echo "Run this from the root of the repository." >&2; exit 1; }

# Moves a file if it is still at its old place.
move() { if [ -e "$1" ]; then git mv "$1" "$2"; fi; }
convert=kit/crates/decker-convert/src
panel=kit/apps/ui/src/parts/bibliography
move kit/crates/decker-session/src/works.rs kit/crates/decker-session/src/bib_entries.rs
move $convert/docx/works.rs $convert/docx/bibliography.rs
move $convert/from_docx/works.rs $convert/from_docx/bibliography.rs
move $convert/from_latex/works.rs $convert/from_latex/listed.rs
move $convert/from_latex/listed-works.csl $convert/from_latex/listed-entries.csl
move $panel/works.ts $panel/bibEntries.ts
move $panel/works.test.ts $panel/bibEntries.test.ts
move $panel/WorkForm.svelte $panel/BibEntryForm.svelte
move $panel/WorkRow.svelte $panel/BibEntryItem.svelte

# The files to read: text that decker's authors wrote. The generated wire is left out (it is made
# again), and so are what others wrote, the history and the audits, which speak of the old words.
git ls-files --cached --others --exclude-standard -- kit docs README.md .github |
  grep -E '\.(rs|ts|svelte|mjs|js|py|md|toml|json|csl|typ|css|html|yml|sh|bib)$' |
  grep -vE '/wire/|/_wire/|/packages/preview/|/dictionaries/|/fonts/|LICENSE|package-lock|docs/dev/(history\.md|wording\.md|glossary\.md|audits/)|kit/tools/renames/|apps/ui/src/words/rules\.test\.ts|kit/tests/files/' |
  while read -r file; do if [ -f "$file" ]; then echo "$file"; fi; done |
  xargs grep -lE '[wW]ork|WORK' |
  xargs perl -i "$(dirname "$0")/01-work-entry.pl"

# What the test of the old files expects to read: it names the calls it makes.
sed -i 's/^Works:/BibEntries:/' kit/tests/files/*/*.txt

# The generated wire keeps no file of the old names; the new ones are made by the commands below.
( cd kit/apps/ui/src/wire && rm -f Work.ts Works.ts WorkEdit.ts WorkField.ts WorkChanged.ts LibraryWork.ts )
echo "Now, in kit/: cargo fmt --all && cargo run -q -p decker-host --example wire && python3 python/tools/wire.py"
