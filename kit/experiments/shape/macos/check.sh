#!/bin/bash
# What a real Mac says of several apps that share one library. Lines that start with SHAPE are the
# answers; it does not stop at a bad one. Needs the command line tools of Xcode.
cd "$(dirname "$0")" || exit 1
work=$(mktemp -d); disk="$work/shape"; mkdir -p "$disk"
answer() { echo "SHAPE $1 = ${2//$'\n'/ | }"; }

app() { # app <Name> <ending>: makes "shape <Name>.app"
  local contents="$disk/shape $1.app/Contents"; mkdir -p "$contents/MacOS"
  cc -Os -o "$contents/MacOS/shape-$2" launcher.c
  cat > "$contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>shape-$2</string><key>CFBundleIdentifier</key><string>org.decker.shape.$2</string>
<key>CFBundleName</key><string>shape $1</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleShortVersionString</key><string>1</string>
<key>CFBundleDocumentTypes</key><array><dict><key>CFBundleTypeName</key><string>shape $1 file</string><key>CFBundleTypeRole</key><string>Editor</string><key>LSHandlerRank</key><string>Owner</string><key>CFBundleTypeExtensions</key><array><string>shp$2</string></array></dict></array>
</dict></plist>
P
}
app Write write; app Stage stage
mkdir "$disk/shape Write.app/Contents/Frameworks"; library="$disk/shape Write.app/Contents/Frameworks/libshape.dylib"
cc -dynamiclib -fobjc-arc -framework Cocoa -install_name @rpath/libshape.dylib -o "$library" shape.m
ls -l "$disk/shape Stage.app/Contents/MacOS"

sign() { # sign <options>: the library first, then the bundles
  codesign --force --sign - $1 "$library" && for one in Write Stage; do codesign --force --sign - $1 "$disk/shape $one.app"; done
}
sign ""
for one in Write Stage; do answer "signature of $one" "$(codesign --verify --strict --verbose=2 "$disk/shape $one.app" 2>&1)"; done

# As a person has them: dragged from an image to a folder.
hdiutil create -quiet -volname shape -srcfolder "$disk" -ov -format UDZO "$work/shape.dmg"; hdiutil attach -quiet -nobrowse -mountpoint "$work/volume" "$work/shape.dmg"
here="$HOME/Applications/shape"; rm -rf "$here"; mkdir -p "$HOME/Applications"; cp -R "$work/volume" "$here" 2>/dev/null; hdiutil detach -quiet "$work/volume"
register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
for one in Write Stage; do "$register" -f "$here/shape $one.app"; done
rm -f /tmp/shape.log
for one in Write Stage; do open "$here/shape $one.app" 2>&1; done; sleep 5
echo x > "$work/a.shpstage"; open "$work/a.shpstage" 2>&1; sleep 4
answer "both running" "$(cat /tmp/shape.log 2>&1)"
answer "the Dock's list" "$(lsappinfo list | grep -A3 'shape' | grep -E 'ASN|bundleID|bundle path')"
pkill -f "shape-(write|stage)"; sleep 1

# One app alone, without the one that holds the library.
alone="$work/alone"; mkdir "$alone"; cp -R "$here/shape Stage.app" "$alone/"
answer "Stage alone" "$("$alone/shape Stage.app/Contents/MacOS/shape-stage" 2>&1)"

# The hardened runtime, which notarization asks for: a library of another identity is refused, so
# all must be signed with one developer's identity. An ad hoc signature has no identity: it is refused.
sign "--options runtime"
"$disk/shape Stage.app/Contents/MacOS/shape-stage" > "$work/hard" 2>&1 & sleep 3; kill $! 2>/dev/null
answer "hardened, ad hoc" "$(cat "$work/hard")"
cat > "$work/allow.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>com.apple.security.cs.disable-library-validation</key><true/></dict></plist>
P
codesign --force --sign - --options runtime --entitlements "$work/allow.plist" "$disk/shape Stage.app"
"$disk/shape Stage.app/Contents/MacOS/shape-stage" > "$work/hard" 2>&1 & hard=$!; sleep 3
kill -0 $hard 2>/dev/null && answer "hardened, ad hoc, library validation off" "runs" || answer "hardened, ad hoc, library validation off" "$(cat "$work/hard")"
kill $hard 2>/dev/null

# The other way, a link inside the bundle to the shared program: what the signature says of it.
linked="$disk/shape Linked.app"; cp -R "$disk/shape Stage.app" "$linked"; rm "$linked/Contents/MacOS/shape-stage"
ln -s "../../../shape Write.app/Contents/MacOS/shape-write" "$linked/Contents/MacOS/shape-stage"
answer "a link as the program" "$(codesign --force --sign - "$linked" 2>&1)"
cp "$disk/shape Stage.app/Contents/MacOS/shape-stage" "$work/real"; rm "$linked/Contents/MacOS/shape-stage"; cp "$work/real" "$linked/Contents/MacOS/shape-stage"
ln -s "../../../shape Write.app/Contents/MacOS/shape-write" "$linked/Contents/MacOS/shared"
answer "a link beside the program" "$(codesign --force --sign - "$linked" 2>&1; codesign --verify --strict "$linked" 2>&1)"

# Rust in place of the library.
rustc --crate-type cdylib -O -o "$library" rust.rs 2>&1 | tail -3
codesign --force --sign - "$library"; codesign --force --sign - "$disk/shape Stage.app"
"$disk/shape Stage.app/Contents/MacOS/shape-stage" one "two words"; answer "rust's exit code (7)" $?
exit 0
