#!/bin/bash
# Gives what decker writes to the programs it is written for, and fails when one of them refuses it.
#
#   kit/tests/outside/run.sh [check…]        (all of them by default)
#
#   openxml   Word and PowerPoint files, by the validator of the Open XML SDK (needs `dotnet`)
#   pandoc    the Markdown for pandoc, with pandoc-crossref
#   typst     the Typst projects, by Typst's own command: the pages must be decker's (needs `pdftoppm`)
#   latex     the LaTeX folder in the layout of each journal whose class is installed (latexmk)
#   mcp       the MCP server, by the official Python SDK (needs `pip install mcp jsonschema`)
#
# A program that is not installed fails its check: name the checks you can run. `DECKER` is the program to
# try (default: `target/debug/decker`), `PYTHON` the Python with the SDK, `KEEP` a new folder for what is written.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
decker="${DECKER:-$here/../../target/debug/decker}"
[ -x "$decker" ] || { echo "no $decker: run cargo build -p decker" >&2; exit 1; }
decker="$(cd "$(dirname "$decker")" && pwd)/$(basename "$decker")"
work="${KEEP:-$(mktemp -d)}"
[ -n "${KEEP:-}" ] || trap 'rm -rf "$work"' EXIT
mkdir -p "$work"
work="$(cd "$work" && pwd)"
failed=0

# Runs a command quietly; says whether it passed, and what it printed when it did not.
try() {
  local what="$1" log="$work/last.log"
  shift
  if "$@" > "$log" 2>&1; then echo "ok    $what"; else
    echo "FAIL  $what"
    tail -n 40 "$log"
    failed=1
  fi
}

openxml() {
  try "decker writes a Word file" "$decker" export "$here/paper" --to word -o "$work/paper.docx"
  try "decker writes a PowerPoint file" "$decker" export "$here/talk" --to powerpoint -o "$work/talk.pptx"
  # The same two for a blind review: without names, dates and metadata.
  for name in paper talk; do
    cp -r "$here/$name" "$work/blind-$name"
    sed -i 's/^\[file\]$/[file]\nanonymous = true/; s/^title = /hide_authors = true\ntitle = /' "$work/blind-$name"/{document.md,presentation.toml} 2> /dev/null
  done
  try "decker writes an anonymous Word file" "$decker" export "$work/blind-paper" --to word -o "$work/blind.docx"
  try "decker writes an anonymous PowerPoint file" "$decker" export "$work/blind-talk" --to powerpoint -o "$work/blind.pptx"
  # Built outside the repository, so that no file of the build is left in it.
  cp -r "$here/openxml" "$work/openxml"
  try "the Open XML SDK accepts them" dotnet run --project "$work/openxml" -- "$work"/{paper,blind}.docx "$work"/{talk,blind}.pptx
}

pandoc_reads() {
  (cd "$work/pandoc" && command pandoc main.md --filter pandoc-crossref --citeproc --standalone --output "$1")
}

pandoc() {
  try "decker writes Markdown for pandoc" "$decker" export "$here/paper" --to pandoc -o "$work/pandoc"
  for output in paper.html paper.docx; do try "pandoc makes $output" pandoc_reads "$output"; done
}

# Draws the pages of two PDFs and compares them, dot by dot.
same_pages() {
  mkdir -p "$1-pages" "$2-pages"
  pdftoppm -r 80 "$1.pdf" "$1-pages/p" && pdftoppm -r 80 "$2.pdf" "$2-pages/p" && diff -rq "$1-pages" "$2-pages"
}

typst() {
  # With the fonts Typst and decker both carry, on every machine: a letter that has none is an empty box
  # in both. Typst has an option for that. decker borrows a font of the computer (`borrowed.rs`), and
  # finds them as fontconfig says: here, in a folder that is empty.
  local what no_fonts="$work/no-fonts.conf"
  mkdir -p "$work/no-fonts"
  echo "<fontconfig><dir>$work/no-fonts</dir></fontconfig>" > "$no_fonts"
  for what in paper talk; do
    try "decker writes the $what as a Typst project" env FONTCONFIG_FILE="$no_fonts" "$decker" export "$here/$what" --to typst -o "$work/typst-$what"
    try "typst compiles the $what" command typst compile --ignore-system-fonts "$work/typst-$what/main.typ" "$work/typst-$what.pdf"
    try "decker typesets the $what" env FONTCONFIG_FILE="$no_fonts" "$decker" typeset "$here/$what" -o "$work/decker-$what.pdf"
    try "the pages of the $what are the same" same_pages "$work/typst-$what" "$work/decker-$what"
  done
}

# latexmk gives an error when a citation or a reference is not found, too.
latexmk_makes() {
  local program=-pdf
  [ -f "$1/latexmkrc" ] && program=
  (cd "$1" && latexmk $program -interaction=nonstopmode main.tex) || { grep -a -A4 "^!" "$1/main.log"; return 1; }
}

latex() {
  try "decker writes a LaTeX folder" "$decker" export "$here/paper" --to latex -o "$work/latex"
  # The paper holds Japanese, Arabic and an emoji: it is for LuaLaTeX.
  try "lualatex typesets it" latexmk_makes "$work/latex"
  # Without them, in the layouts of the journals: a class, then the layouts that ask for it.
  while IFS=: read -r class layout; do
    if ! kpsewhich "$class.cls" > /dev/null; then echo "skip  $layout: $class.cls is not installed"; continue; fi
    local name="${layout// /-}"
    cp -r "$here/paper" "$work/$name-paper"
    # The layout takes the place of the one of the paper, the last part of its header.
    awk -v base="$layout" '
      /^\+\+\+$/ { fences += 1; if (fences == 2) printf "[layout]\nbase = \"%s\"\n\n", base; skip = 0 }
      fences == 1 && /^\[layout/ { skip = 1 }
      !skip { gsub(/日本語, العربية, emoji 🌊 and/, "and"); print }
    ' "$here/paper/document.md" > "$work/$name-paper/document.md"
    try "decker writes: $layout" "$decker" export "$work/$name-paper" --to latex -o "$work/$name"
    try "pdflatex typesets: $layout" latexmk_makes "$work/$name"
  done <<'LAYOUTS'
article:A4 article
article:Two-column article
report:Technical report
report:Thesis
report:Book
jfm:JFM
elsarticle:Elsevier article
elsarticle:Elsevier 5p
IEEEtran:IEEE journal
revtex4-2:APS (REVTeX)
llncs:Springer LNCS
svjour3:Springer journal
mnras:MNRAS
aa:A&A
acmart:ACM
acmart:ACM small
amsart:AMS article
aastex631:AAS journal
LAYOUTS
}

mcp() {
  mkdir -p "$work/assistant"
  cp -r "$here/paper" "$here/talk" "$work/assistant"
  try "the MCP Python SDK drives the server" "${PYTHON:-python3}" "$here/mcp_client.py" "$decker" "$work/assistant"
}

if [ $# -eq 0 ]; then set -- openxml pandoc typst latex mcp; fi
for check in "$@"; do
  case "$check" in
    openxml | pandoc | typst | latex | mcp) "$check" ;;
    *) echo "no check named $check" >&2; exit 1 ;;
  esac
done
exit "$failed"
