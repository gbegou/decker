#!/usr/bin/env bash
# Writes "color" the American way, in names, codes, comments and docs.
#
# Run it from the root of the repository: `bash kit/tools/renames/02-colour-color.sh`. Running it
# again changes nothing.
#
# "Colour" stays where it is the British spelling that is spoken of: the dictionaries, the tests
# of the spell checker, the rule that finds British words, an example that replaces the word.
set -euo pipefail
[ -d kit/crates ] || { echo "Run this from the root of the repository." >&2; exit 1; }

# What others wrote, the generated wire, the history and the audits are left out.
git ls-files --cached --others --exclude-standard -- kit docs branding README.md .github |
  grep -E '\.(rs|ts|svelte|mjs|js|py|md|toml|json|csl|typ|css|html|yml|sh|txt)$' |
  grep -vE '/wire/|/_wire/|/packages/preview/|/dictionaries/|/fonts/|LICENSE|package-lock|docs/dev/(history\.md|audits/)|kit/tools/renames/|decker-spell/src/|apps/ui/src/words/rules(\.test)?\.ts' |
  while read -r file; do if [ -f "$file" ]; then echo "$file"; fi; done |
  { xargs grep -liE 'colour' || true; } |
  xargs -r sed -i -E '/"colou?r", ?"colou?r"|asked for by many journals|"organise", "colour"/! {
    s/colour/color/g; s/Colour/Color/g; s/COLOUR/COLOR/g
  }'

# A test refuses a field that does not exist: the British word was one, the American is not.
sed -i -E 's/"type": "text", "color": "red"/"type": "text", "tint": "red"/; s/said\.contains\("color"\), "\{said\}"/said.contains("tint"), "{said}"/' \
  kit/crates/decker-slides/src/format/fields.rs
