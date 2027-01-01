#!/bin/bash
# Checks the Linux package of decker as a person would get it, without touching this
# computer (unless you ask with --install). Run it in `kit/` after `npm run installer`:
#
#   installer/verify-linux.sh [package.deb] [--install]
#
# What it checks, in order:
#   1. the package holds every file it should, with the right permissions;
#   2. the menu entries are valid (`desktop-file-validate`, or a plain check without it);
#   3. the program is linked against libraries that exist (`ldd`);
#   4. the command line starts and says the version of the package;
#   5. a macro run through the installed program imports the Python package from the
#      installed place (/usr/lib/decker/python), not from a source checkout;
#   6. each of the four apps starts in a window on a virtual screen (xvfb-run) and passes its
#      `npm run smoke` (that needs `npm ci` in kit/apps, tauri-driver, WebKitWebDriver, xdotool, xclip);
#      then the system opens a .dkw and a .dks with them, by the package's file types and menu entries;
#   7. with --install (needs root; it really installs): `dpkg -i`, the same checks on /usr,
#      then `dpkg -r` and a check that nothing is left behind.
# It stops at the first step that fails.
set -euo pipefail
cd "$(dirname "$0")/.."

install=no
deb=
for argument in "$@"; do
  case "$argument" in
    --install) install=yes ;;
    *) deb="$argument" ;;
  esac
done
deb=${deb:-$(ls -t "${CARGO_TARGET_DIR:-target}"/installer/decker_*.deb | head -1)}
echo "package: $deb ($(du -h "$deb" | cut -f1))"

fail() { echo "FAILED: $*" >&2; exit 1; }

# The package is unpacked into a folder of its own, as if it were the root of a disk.
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
dpkg-deb -x "$deb" "$root"
dpkg-deb -e "$deb" "$root/DEBIAN"
version=$(dpkg-deb -f "$deb" Version)

echo "1. files"
for file in usr/bin/decker \
            usr/lib/decker/python/decker_kit/__init__.py \
            usr/share/applications/decker-write.desktop usr/share/applications/decker-stage.desktop \
            usr/share/applications/decker-talk.desktop \
            usr/share/icons/hicolor/128x128/apps/decker-write.png usr/share/icons/hicolor/128x128/apps/decker-stage.png \
            usr/share/icons/hicolor/128x128/apps/decker-talk.png \
            usr/share/applications/decker-bibliography.desktop usr/share/applications/decker-notations.desktop \
            usr/share/icons/hicolor/512x512/apps/decker-bibliography.png \
            usr/share/icons/hicolor/512x512/apps/decker-notations.png \
            usr/share/doc/decker/copyright usr/share/doc/decker/LICENSE-MIT; do
  [ -f "$root/$file" ] || fail "missing from the package: $file"
done
[ -x "$root/usr/bin/decker" ] || fail "not executable: decker"
# Each app is a link to the one program.
for app in write stage talk library; do
  [ "$(readlink "$root/usr/bin/decker-$app")" = decker ] || fail "decker-$app is not a link to decker"
done
# The package holds nothing outside /usr (and its own DEBIAN control files).
outside=$(cd "$root" && ls -A | grep -v -e '^usr$' -e '^DEBIAN$' || true)
[ -z "$outside" ] || fail "files outside /usr: $outside"
echo "   ok: $(find "$root/usr" -type f | wc -l) files, $(du -sh "$root/usr" | cut -f1) installed"

echo "2. menu entries"
for entry in "$root"/usr/share/applications/*.desktop; do
  if command -v desktop-file-validate > /dev/null; then
    desktop-file-validate "$entry" || fail "invalid: $entry"
  else
    # No validator here: at least the keys the menu needs, and an Exec that names a program of the package.
    for key in Type Name Exec Icon Categories; do grep -q "^$key=" "$entry" || fail "$entry has no $key"; done
    program=$(sed -n 's/^Exec=\([^ ]*\).*/\1/p' "$entry")
    [ -x "$root/usr/bin/$program" ] || fail "$entry starts $program, which is not in the package"
  fi
done
command -v desktop-file-validate > /dev/null && echo "   ok: desktop-file-validate" || echo "   ok: keys checked (desktop-file-validate is not installed)"

# The file types: the mime package exists, names both endings, and each app's entry opens its type.
mime="$root/usr/share/mime/packages/decker.xml"
[ -f "$mime" ] || fail "no mime package (the .dkw and .dks types)"
grep -q '\*\.dkw' "$mime" && grep -q '\*\.dks' "$mime" || fail "the mime package lacks .dkw or .dks"
command -v xmllint > /dev/null && { xmllint --noout "$mime" || fail "the mime package is not well formed"; }
grep -q 'application/vnd.decker.write' "$root/usr/share/applications/decker-write.desktop" || fail "Write does not open .dkw"
grep -q 'application/vnd.decker.stage' "$root/usr/share/applications/decker-stage.desktop" || fail "Stage does not open .dks"
# decker takes nobody's .bib files over (see linux.mjs).
if grep -lE 'bibtex|application/toml' "$root"/usr/share/applications/*.desktop; then fail "an entry names .bib or .toml files"; fi
echo "   ok: file types .dkw and .dks"

echo "3. libraries"
if ldd "$root/usr/bin/decker" | grep "not found"; then fail "decker needs a library this computer lacks"; fi
echo "   ok: every library of the program is found"

echo "4. the command line"
said=$("$root/usr/bin/decker" --version)
[ "$said" = "decker $version" ] || fail "decker --version says '$said', the package is $version"
echo "   ok: $said"
"$root/usr/bin/decker" doctor || fail "decker doctor found something broken"

echo "5. a macro finds the Python package of the installed layout"
python3 "$(dirname "$0")/macro_from_installed.py" "$root/usr/bin/decker" "$root/usr/lib/decker/python/decker_kit" || fail "the macro did not import the installed package"

# Downloaded from GitHub, 33 MB: only when it is asked for, as CI does.
if [ -n "${DECKER_GET_PYTHON:-}" ]; then
  echo "   and on decker's own Python, downloaded, as if the computer had no other"
  python3 "$(dirname "$0")/macro_from_installed.py" "$root/usr/bin/decker" "$root/usr/lib/decker/python/decker_kit" --own || fail "no macro ran on decker's own Python"
fi

echo "6. the four apps start (virtual screen)"
for app in write stage talk library; do
  (cd apps/$app && env "DECKER_PROGRAM=$root/usr/bin/decker" npm run --silent smoke) || fail "decker $app: the smoke test failed"
done

echo "   and a double-click on a document and on a presentation starts them"
node "$(dirname "$0")/open_by_association.mjs" "$root" || fail "a double-click does not open decker"

if [ "$install" = yes ]; then
  echo "7. real installation"
  [ "$(id -u)" = 0 ] || fail "--install needs root"
  dpkg -i "$deb"
  [ "$(command -v decker)" = /usr/bin/decker ] || fail "decker is not on the PATH"
  [ "$(decker --version)" = "decker $version" ] || fail "the installed decker has another version"
  decker doctor || fail "decker doctor found something broken once installed"
  # Run a macro as root, which makes Python write caches into /usr/lib/decker: removal must still clean it.
  python3 "$(dirname "$0")/macro_from_installed.py" /usr/bin/decker /usr/lib/decker/python/decker_kit > /dev/null || true
  dpkg -r decker
  left=$(ls -d /usr/lib/decker /usr/bin/decker /usr/bin/decker-* /usr/share/applications/decker-* /usr/share/mime/packages/decker.xml \
              /usr/share/icons/hicolor/*/apps/decker-* /usr/share/doc/decker 2> /dev/null || true)
  [ -z "$left" ] || fail "left behind after removal: $left"
  echo "   ok: installed, ran, removed; nothing left"
fi
echo "verify-linux: all passed"
