#!/usr/bin/env bash
# Calls what a layout keeps for a title or a text a *placeholder* in Stage's canvas and panels, as
# the wire and the file do already, not a "place": `slides/placeholders.ts`, `Placeholders.svelte`,
# `EmptyPlaceholders.svelte`, the texts `placeholder.*`.
#
# Run it from the root of the repository: `bash kit/tools/renames/09-placeholder.sh`. Running it
# again changes nothing.
#
# "Place" stays where it is a position: in a text, on a slide, in a talk.
set -euo pipefail
[ -d kit/crates ] || { echo "Run this from the root of the repository." >&2; exit 1; }

# Moves a file, unless it was moved before.
move() { if [ -f "$1" ]; then git mv "$1" "$2"; fi; }
ui=kit/apps/ui/src
move "$ui/slides/places.ts" "$ui/slides/placeholders.ts"
move "$ui/slides/places.test.ts" "$ui/slides/placeholders.test.ts"
move "$ui/parts/slides/Places.svelte" "$ui/parts/slides/Placeholders.svelte"
move "$ui/parts/slides/EmptyPlaces.svelte" "$ui/parts/slides/EmptyPlaceholders.svelte"

# Names, and the phrases that say of what.
git ls-files --cached --others --exclude-standard -- kit/apps kit/crates/decker-slides/src docs/dev/architecture docs/dev/recipes.md |
  grep -E '\.(rs|ts|svelte|mjs|md)$' | grep -vE '/wire/' |
  while read -r file; do if [ -f "$file" ]; then echo "$file"; fi; done |
  { xargs grep -lE '[pP]lace|PLACE_' || true; } |
  xargs -r perl -0777 -i -pe '
    s/slides\/places\b/slides\/placeholders/g;
    s/"\.\/places"/".\/placeholders"/g;
    s/\bEmptyPlaces\b/EmptyPlaceholders/g;
    s/\bslides\/Places\.svelte/slides\/Placeholders.svelte/g;
    s/import Places from "\.\/Places\.svelte"/import Placeholders from ".\/Placeholders.svelte"/g;
    s/<Places \{design\}/<Placeholders {design}/g;
    s/\bPLACE_(KINDS|FIELDS|RECT)\b/PLACEHOLDER_$1/g;
    s/\bwithPlace\b/withPlaceholder/g;
    s/\bemptyPlace\b/emptyPlaceholder/g;
    s/\bempty_place\b/empty_placeholder/g;
    s/\bplaceName\b/placeholderName/g if $ARGV =~ m{parts\/slides\/|slides\/placeholders};
    s/\bPlaceKind\b/PlaceholderKind/g if $ARGV =~ m{slides\/placeholders};
    s/data-empty-place\b/data-empty-placeholder/g;
    s/data-place-(outline|add|remove)\b/data-placeholder-$1/g;
    s/\[data-place="(title|subtitle|body\d*)"/[data-placeholder="$1"/g;
    s/"place\.(heading|addTitle|addSubtitle|addText|title|subtitle|body|remove|bold|bullets|prefix|prefixHint)"/"placeholder.$1"/g;
    s/class="place" data-placeholder/class="placeholder" data-placeholder/g;
    s/class="place-name"/class="placeholder-name"/g;
    s/\bplaces? of the layout being edited/placeholders of the layout being edited/g;
    s/\bempty place of the layout/empty placeholder of the layout/g;
    s/\bplace( of|s of) (a|the) (layout|theme)\b/($1 eq " of" ? "placeholder" : "placeholders") . " of $2 $3"/ge;
    s/first text place of the layout/first text placeholder of the layout/g;
  '

# The files that are about nothing else.
for file in "$ui/slides/placeholders.ts" "$ui/slides/placeholders.test.ts" "$ui/parts/slides/Placeholders.svelte" "$ui/parts/slides/EmptyPlaceholders.svelte"; do
  perl -0777 -i -pe '
    s/\bplacesOf\b/placeholdersOf/g;
    s/\bplaces\b/placeholders/g;
    s/\bplace\b(?!-)/placeholder/g;
    s/data-place=/data-placeholder=/g;
  ' "$file"
done
perl -0777 -i -pe 's/\bplacesOf\b/placeholdersOf/g' "$ui/parts/slides/SlideCanvas.svelte"
perl -0777 -i -pe 's/^  \.place(-name)? \{/  .placeholder$1 {/gm' "$ui/parts/slides/Overlay.svelte"

echo "Now, in kit/: cargo fmt --all && cargo run -q -p decker-host --example wire && python3 python/tools/wire.py"
