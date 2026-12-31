#!/bin/bash
# Checks the disk image of macOS: what it holds, that each app starts, and that a file opened in the
# Finder arrives. Run by CI on a fresh Mac: it puts the apps in ~/Applications, and stops every decker.
#   verify-macos.sh <decker-....dmg>
set -euo pipefail
image=$1
show="$(dirname "$0")/../tests/files/2026-12/talk.dks"
work=$(mktemp -d)
work=$(cd "$work" && pwd -P)
disk="$work/disk"
log="$HOME/Library/Application Support/decker/logs/decker.log"
fail() { echo "FAILED: $1"; echo "--- the log"; tail -40 "$log" 2>/dev/null || true; exit 1; }
stop_all() { pkill -f "MacOS/decker" || true; sleep 2; }
# The name of the bundle of an app: decker Write.
bundle() { echo "decker $(echo "${1:0:1}" | tr '[:lower:]' '[:upper:]')${1:1}"; }
# Waits until the log says that a file was opened, once: `opened <file> <what>`.
opened() {
  for _ in $(seq 60); do grep -qF "of $1" "$log" 2>/dev/null && break; sleep 1; done
  sleep 3
  local times; times=$(grep -cF " of $1" "$log" || true)
  [ "$times" = 1 ] || fail "$2: opened $times times"
  echo "ok: $2"
}
# How many programs of an app run.
running() { pgrep -f "MacOS/decker-$1" | wc -l | tr -d ' '; }

hdiutil attach "$image" -mountpoint "$disk" -nobrowse -quiet
trap 'stop_all; hdiutil detach "$disk" -force -quiet' EXIT
for app in write stage talk library; do codesign --verify --deep --strict "$disk/$(bundle $app).app"; done
decker="$disk/decker Write.app/Contents/MacOS/decker"
"$decker" --version
test -f "$disk/decker Stage.app/Contents/Resources/python/decker_kit/__init__.py"
echo "SIZE image $(du -m "$image" | cut -f1) MB, apps $(du -cm "$disk"/*.app | tail -1 | cut -f1) MB"

# Each app starts and is still there after a few seconds.
for app in write stage talk library; do
  "$disk/$(bundle $app).app/Contents/MacOS/decker-$app" & started=$!
  sleep 8
  kill -0 $started || fail "$(bundle $app) stopped by itself"
  kill $started; wait $started || true
done
# Without decker Write, which holds the library, an app says so.
mkdir "$work/alone" && cp -R "$disk/decker Stage.app" "$work/alone/"
said=$(DECKER_DRIVEN=1 "$work/alone/decker Stage.app/Contents/MacOS/decker-stage" 2>&1) && fail "started alone"
echo "alone: $said"; grep -q "needs decker Write" <<< "$said"
rm -r "$work/alone"

# Opened as a person does, each is an app of its own for the system.
mkdir -p ~/Applications && cp -R "$disk"/*.app ~/Applications/
for app in write stage talk library; do open "$HOME/Applications/$(bundle $app).app"; done; sleep 10
lsappinfo list | grep bundleID | grep decker
for app in write stage talk library; do lsappinfo list | grep -q "bundleID=\"org.decker.$app\"" || fail "no $app for the system"; done
stop_all

# Files opened in the Finder (`open` sends what a double-click does).
printf '# One\n\nA text.\n' > "$work/one.md"
for name in one two three; do "$decker" import "$work/one.md" -o "$work/$name.dkw"; done
cp "$show" "$work/show.dks"; cp "$show" "$work/other.dks"
printf '@book{knuth, title = {The TeXbook}, author = {Donald Knuth}, year = 1984}\n' > "$work/library.bib"
open "$work/one.dkw";                              opened "$work/one.dkw" "a document starts Write"
open "$work/two.dkw";                              opened "$work/two.dkw" "a second one has a window of its own"
[ "$(running write)" = 2 ] || fail "$(running write) programs of Write for two documents"
open "$work/one.dkw"; sleep 5
[ "$(running stage)" = 0 ] || fail "Stage runs"
stop_all
open -a "$HOME/Applications/decker Write.app"; sleep 8
open "$work/three.dkw";                            opened "$work/three.dkw" "a document takes the free window"
[ "$(running write)" = 1 ] || fail "$(running write) programs of Write for one document"
open "$work/show.dks";                             opened "$work/show.dks" "a presentation starts Stage"
open -a "$HOME/Applications/decker Talk.app" "$work/other.dks"
opened "$work/other.dks" "a presentation, opened with Talk"
stop_all
open -a "$HOME/Applications/decker Library.app" "$work/library.bib"; sleep 10
[ "$(running library)" = 1 ] || fail "$(running library) programs of Library for a file"
grep -F "hands over $work/library.bib" "$log" || fail "Library was not given the file"
echo "ok: a library, opened with Library"
stop_all
# From a terminal: the system hands the words of the command line over too; they open nothing more.
"$decker" import "$work/one.md" -o "$work/four.dkw"
"$HOME/Applications/decker Write.app/Contents/MacOS/decker" write "$work/four.dkw" &
opened "$work/four.dkw" "a document named in a terminal"
[ "$(running write)" = 0 ] || fail "$(running write) more programs of Write"
stop_all
# Cmd+Q comes to the app, which asks about unsaved work; the usual Quit of a Mac ends it unheard. The
# system lets a script press keys only where it was allowed to.
open -a "$HOME/Applications/decker Write.app"; sleep 8
if osascript -e 'tell application "decker Write" to activate' -e 'delay 1' -e 'tell application "System Events" to keystroke "q" using command down'; then
  sleep 4
  grep -qF "asked to quit" "$log" || fail "Cmd+Q did not come to the app"
  [ "$(running write)" = 0 ] || fail "Write runs after Cmd+Q with nothing unsaved"
  echo "ok: Cmd+Q asks the app"
  # Quit in the Dock, and a Mac that shuts down, ask nothing: what was typed a moment before is kept. This is
  # the message the Dock sends. The copy written every 15 seconds is not there yet.
  "$decker" import "$work/one.md" -o "$work/five.dkw"
  open "$work/five.dkw";                           opened "$work/five.dkw" "a document to type in"
  osascript -e 'tell application "decker Write" to activate' -e 'delay 1' -e 'tell application "System Events" to keystroke "Kept word "'
  sleep 1
  osascript -e 'tell application "decker Write" to quit'
  for _ in $(seq 10); do [ "$(running write)" = 0 ] && break; sleep 1; done
  [ "$(running write)" = 0 ] || fail "Write runs after the Quit of the system"
  grep -rqF "Kept word" "$HOME/Library/Application Support/decker/open" || fail "what was typed before the Quit of the system is lost"
  echo "ok: the Quit of the system keeps what was typed"
else
  echo "not checked: Cmd+Q and the Quit of the system (keys cannot be pressed from here)"
fi
echo "All passed"
