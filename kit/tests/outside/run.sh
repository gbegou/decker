#!/bin/bash
# Gives what decker writes to the programs it is written for, and fails when one of them refuses it.
#
#   kit/tests/outside/run.sh [check…]        (all of them by default)
#
#   openxml   Word and PowerPoint files, by the validator of the Open XML SDK (needs `dotnet`)
#   pandoc    how it reads lists; the Markdown for pandoc, with pandoc-crossref
#   typst     the Typst projects, by Typst's own command: the pages must be decker's (needs `pdftoppm`)
#   verapdf   the PDFs in the standards for archives and for screen readers (needs `mvn` and Java 17)
#   latex     the LaTeX folder in the layout of each journal whose class is installed (latexmk)
#   alike     what the PDF, the LaTeX and the Word file of a paper print, compared (latexmk, `pdftotext`)
#   papers    the LaTeX papers of `papers/`, imported, typeset and exported again (latexmk)
#   mcp       the MCP server, by the official Python SDK (needs `pip install mcp jsonschema`)
#
# A program that is not installed fails its check: name the checks you can run. `DECKER` is the program to
# try (default: `target/debug/decker`), `PYTHON` the Python with the SDK, `KEEP` a new folder for what is written.
set -u -o pipefail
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
  # Apart from the talk: Typst's own command would fetch the package that draws them.
  try "decker writes charts in a PowerPoint file" "$decker" export "$here/charts" --to powerpoint -o "$work/charts.pptx"
  # The same two for a blind review: without names, dates and metadata.
  for name in paper talk; do
    cp -r "$here/$name" "$work/blind-$name"
    sed -i 's/^\[file\]$/[file]\nanonymous = true/; s/^title = /hide_authors = true\ntitle = /' "$work/blind-$name"/{document.md,presentation.toml} 2> /dev/null
  done
  try "decker writes an anonymous Word file" "$decker" export "$work/blind-paper" --to word -o "$work/blind.docx"
  try "decker writes an anonymous PowerPoint file" "$decker" export "$work/blind-talk" --to powerpoint -o "$work/blind.pptx"
  try "decker writes an answer booklet for Word" "$decker" export "$here/exam" --to word --edition booklet -o "$work/booklet.docx"
  # Built outside the repository, so that no file of the build is left in it.
  cp -r "$here/openxml" "$work/openxml"
  try "the Open XML SDK accepts them" dotnet run --project "$work/openxml" -- "$work"/{paper,blind,booklet}.docx "$work"/{talk,blind,charts}.pptx
}

# A reference or an entry that is not found is only said, and attributes pandoc does not know are printed as text.
pandoc_reads() {
  local said
  (cd "$work/pandoc" && command pandoc main.md --filter pandoc-crossref --citeproc --standalone --output "$1") 2>&1 \
    | tee "$work/pandoc.log" || return 1
  if grep -iE "undefined|not found" "$work/pandoc.log"; then return 1; fi
  said="$(command pandoc "$work/pandoc/$1" --to plain --wrap none)" || return 1
  if grep -nE "\{[#.][a-z]+|¿|@[a-z]+:" <<< "$said"; then echo "is printed as text in $1"; return 1; fi
}

pandoc() {
  try "pandoc reads the lists as decker does" "${PYTHON:-python3}" "$here/lists.py"
  try "decker writes Markdown for pandoc" "$decker" export "$here/paper" --to pandoc -o "$work/pandoc"
  for output in paper.html paper.docx; do try "pandoc makes $output" pandoc_reads "$output"; done
}

# Draws the pages of two PDFs and compares them, dot by dot.
same_pages() {
  mkdir -p "$1-pages" "$2-pages"
  pdftoppm -r 80 "$1.pdf" "$1-pages/p" && pdftoppm -r 80 "$2.pdf" "$2-pages/p" && diff -rq "$1-pages" "$2-pages"
}

# Whether each chapter of the thesis that has a file has one in a folder that decker wrote, named in the
# main file by a line made with the pattern.
in_files() {
  local name
  for name in tank theory details; do
    [ -f "$1/chapters/$name.$3" ] || { echo "no $1/chapters/$name.$3"; return 1; }
    # shellcheck disable=SC2059
    grep -qF "$(printf "$2" "$name")" "$1/main.$3" || { cat "$1/main.$3"; return 1; }
  done
}

typst() {
  # With the fonts Typst and decker both carry, on every machine: a letter that has none is an empty box
  # in both. Typst has an option for that. decker borrows a font of the computer (`borrowed.rs`), and
  # finds them as fontconfig says: here, in a folder that is empty. A font that decker alone carries is in the
  # `fonts` folder of the project, which Typst is told of, as in the manual.
  local what no_fonts="$work/no-fonts.conf"
  mkdir -p "$work/no-fonts"
  echo "<fontconfig><dir>$work/no-fonts</dir></fontconfig>" > "$no_fonts"
  for what in paper thesis talk; do
    try "decker writes the $what as a Typst project" env FONTCONFIG_FILE="$no_fonts" "$decker" export "$here/$what" --to typst -o "$work/typst-$what"
    try "typst compiles the $what" command typst compile --ignore-system-fonts --font-path "$work/typst-$what/fonts" "$work/typst-$what/main.typ" "$work/typst-$what.pdf"
    try "decker typesets the $what" env FONTCONFIG_FILE="$no_fonts" "$decker" typeset "$here/$what" -o "$work/decker-$what.pdf"
    try "the pages of the $what are the same" same_pages "$work/typst-$what" "$work/decker-$what"
  done
  # Not all in one file, which is what decker falls back on when the pages differ.
  try "the chapters of the thesis are in files" in_files "$work/typst-thesis" '#include "chapters/%s.typ"' typ
}

verapdf() {
  local what standard files=()
  for what in paper talk; do
    for standard in a-2b a-2a a-3b a-3a a-4 ua-1; do
      local pdf="$work/$what-$standard.pdf" name="${standard#a-}"
      try "decker writes the $what in $standard" "$decker" typeset "$here/$what" --standard "$standard" -o "$pdf"
      files+=("${name/-/}=$pdf")
    done
    try "decker writes the $what in a-2b, anonymous" "$decker" typeset "$here/$what" --standard a-2b --anonymous -o "$work/$what-anonymous.pdf"
    files+=("2b=$work/$what-anonymous.pdf")
  done
  # Built outside the repository, so that no file of the build is left in it.
  cp -r "$here/verapdf" "$work/verapdf"
  try "veraPDF accepts them all" mvn --quiet --batch-mode --file "$work/verapdf/pom.xml" compile exec:java -Dexec.args="${files[*]}"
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
  # Numbers in words, running heads and notes that the class does not have.
  try "decker writes an exam and its solutions" "$decker" export "$here/exam" --to latex --edition key -o "$work/exam"
  try "pdflatex typesets it" latexmk_makes "$work/exam"
  try "decker writes its answer booklet" "$decker" export "$here/exam" --to latex --edition booklet -o "$work/booklet"
  try "pdflatex typesets it" latexmk_makes "$work/booklet"
  # A thesis with its chapters in files, whole, then from the window of one of them.
  try "decker writes a thesis" "$decker" export "$here/thesis" --to latex -o "$work/thesis"
  try "its chapters are in files" in_files "$work/thesis" '\\include{chapters/%s}' tex
  try "pdflatex typesets it" latexmk_makes "$work/thesis"
  try "decker writes one chapter of it" "$decker" export "$here/thesis/chapters/theory.md" --to latex -o "$work/one-chapter"
  try "the others are left out" grep -F '\includeonly{chapters/theory}' "$work/one-chapter/main.tex"
  try "pdflatex typesets it alone" latexmk_makes "$work/one-chapter"
  # The paper without them, in the layouts of the journals: a class, then the layouts that ask for it.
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

# An export differs from the PDF only where the other format forces it.
alike() {
  if ! kpsewhich elsarticle.cls > /dev/null; then echo "skip  alike: elsarticle.cls is not installed"; return; fi
  try "decker typesets the paper to compare" "$decker" typeset "$here/alike" -o "$work/alike.pdf"
  try "decker writes it as LaTeX" "$decker" export "$here/alike" --to latex -o "$work/alike-latex"
  try "pdflatex typesets it" latexmk_makes "$work/alike-latex"
  try "decker writes it for Word" "$decker" export "$here/alike" --to word -o "$work/alike.docx"
  try "the three print the same" "${PYTHON:-python3}" "$here/alike.py" "$work/alike.pdf" "$work/alike-latex/main.pdf" "$work/alike.docx"
}

# Small LaTeX papers, each with one shape that a real one had and that stopped decker or LaTeX: read,
# typeset, and written again as LaTeX. `cargo test -p decker-convert --test papers` looks at their pages.
papers() {
  local paper name
  for paper in "$here"/papers/*.tex; do
    name="$(basename "$paper" .tex)"
    try "decker reads the paper $name" "$decker" import "$paper" -o "$work/papers/$name"
    try "decker typesets $name" "$decker" typeset "$work/papers/$name" -o "$work/papers/$name.pdf"
    try "decker writes $name as LaTeX" "$decker" export "$work/papers/$name" --to latex -o "$work/papers/$name-latex"
    try "LaTeX typesets $name" latexmk_makes "$work/papers/$name-latex"
  done
}

mcp() {
  mkdir -p "$work/assistant"
  cp -r "$here/paper" "$here/talk" "$work/assistant"
  try "the MCP Python SDK drives the server" "${PYTHON:-python3}" "$here/mcp_client.py" "$decker" "$work/assistant"
}

if [ $# -eq 0 ]; then set -- openxml pandoc typst verapdf latex alike papers mcp; fi
for check in "$@"; do
  case "$check" in
    openxml | pandoc | typst | verapdf | latex | alike | papers | mcp) "$check" ;;
    *) echo "no check named $check" >&2; exit 1 ;;
  esac
done
exit "$failed"
