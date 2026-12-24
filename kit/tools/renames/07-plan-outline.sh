#!/usr/bin/env bash
# Calls the list of the sections of a presentation an *outline* everywhere, as the menu does, not
# a "plan": `type = "outline"` in a file, `NewSlide::Outline`, the commands `insertOutline` and
# `newOutlineSlide`, the kept presentation of December 2026.
#
# Run it from the root of the repository: `bash kit/tools/renames/07-plan-outline.sh`. Running it
# again changes nothing.
#
# "Plan" stays where it is a plan of work, how a paste goes (`planPaste`), the plan of the
# PowerPoint layouts (`pptx/master.rs`), the title of a French or a Polish outline.
set -euo pipefail
[ -d kit/crates ] || { echo "Run this from the root of the repository." >&2; exit 1; }

git ls-files --cached --others --exclude-standard -- kit docs/dev/architecture/stage.md docs/dev/python.md |
  grep -E 'apps/stage/|apps/looks/|apps/manual/|ui/src/slides/fields\.ts|ui/src/words/(inspect|stage)\.ts|from_pptx/mod\.rs|pptx/(elements|mod|tests_elements)\.rs|crates/decker-slides/|decker-typeset/(src/slides/|template/slides\.typ|tests/samples/talk/)|kit/python/(README\.md|decker/[a-z_]+\.py|tests/)|architecture/stage\.md|dev/python\.md' |
  grep -vE '/_wire/|\.(png|svg|otf|dks)$' |
  while read -r file; do if [ -f "$file" ]; then echo "$file"; fi; done |
  { xargs grep -lE '[pP]lan' || true; } |
  xargs -r perl -i -pe '
    next if /Not planned|^## 9\. Plan|explan|planned/;
    s/\binsertPlan\b/insertOutline/g;
    s/\bnewPlanSlide\b/newOutlineSlide/g;
    s/inspect\.plan(Color|Highlight|Subsections)?\b/"inspect.outline" . ($1 || "")/ge;
    s/pptx\.plan\b/pptx.outline/g;
    s/slides\.plan\b/slides.outline/g;
    s/^#let plan\(/#let outline(/;
    s/\bself\.plan\(/self.outline(/g;
    s/\bfn plan\(/fn outline(/g;
    s/ElementKind::Outline\(plan\) => self\.outline\(part, placed, plan\)/ElementKind::Outline(outline) => self.outline(part, placed, outline)/;
    s/, plan: &Outline/, outline: &Outline/;
    s/\bplan\.(subsections|highlight|color|size)\b/outline.$1/g;
    s/\bNewSlide::Plan\b/NewSlide::Outline/g;
    s/^(\s+)Plan,$/$1Outline,/;
    s/type: "Plan"/type: "Outline"/g;
    s/: a "plan"\././;
    s/a "plan" slide/an "outline" slide/g;
    s/"plan"/"outline"/g;
    s/`plan`/`outline`/g;
    s/\ba_plan_/an_outline_/g;
    s/`add_outline\(\)` \(the plan\)/`add_outline()` (the sections)/;
    s/_plan_/_outline_/g;
    s/_the_plan\b/_the_outline/g;
    s/\bA plan\b/An outline/g;
    s/\ba plan\b/an outline/g;
    s/\bPlan: /Outline: /g;
    s/\(plan, /(outline, /g;
    s/\bplans\b/outlines/g;
    s/\bplan\b/outline/g;
  '

# The kept file: its presentation says what the element is.
python3 - kit/tests/files/2026-12/talk.dks <<'PYTHON'
import sys
import zipfile

path = sys.argv[1]
with zipfile.ZipFile(path) as old:
    parts = [(one, old.read(one)) for one in old.infolist()]
if any(b'type = "plan"' in content for _, content in parts):
    with zipfile.ZipFile(path, "w") as new:
        for one, content in parts:
            content = content.replace(b'type = "plan"', b'type = "outline"').replace(b": a plan, then", b": an outline, then")
            new.writestr(one, content)
PYTHON

echo "Now, in kit/: cargo fmt --all && cargo run -q -p decker-host --example wire && python3 python/tools/wire.py"
