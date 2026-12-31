// macOS: one disk image, `decker-<version>.dmg`, that holds the four apps (drag them to
// Applications). Each `.app` is made here: a folder with a program, a property list (Info.plist)
// and the icon. That is all a Tauri bundle is, too.
//
// What it installs, and where:
//   decker Write.app, Stage.app, Talk.app, Library.app     in Applications (by dragging)
//   decker Write.app/Contents/Frameworks/libdecker_mac.dylib   all of decker, once (kit/crates/decker-mac)
//   Contents/MacOS/decker-write (-stage, -talk, -library)  a small program that loads it, whose name
//     says which app it is (kit/crates/decker-mode)
//   decker Write.app/Contents/MacOS/decker                 the command line: a link to that program
//   Contents/Resources/python/decker_kit                       the Python package for the macros
// An app without decker Write beside it or in Applications says that it needs it.
// Uninstalling is dragging the apps to the Trash, as for any Mac app.
//
// CI makes the image and starts each app at each push; nobody has used them on a Mac yet: see
// docs/dev/installer.md, "First test on macOS". Needs macOS (it uses
// `hdiutil` and `codesign`, which come with the system). Builds for the Mac it runs on
// (Apple silicon or Intel), not both.

import { copyFileSync, lstatSync, mkdirSync, readdirSync, symlinkSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { carryPython } from "./python.mjs";
import { apps, copyPythonPackage, freshFolder, icon, kit, notices, out, run, target, version } from "./common.mjs";

/** The files decker Library opens: named by their endings, since macOS has no type for `.bib`. */
const LIBRARY_TYPES = `  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key><string>Library</string>
      <key>CFBundleTypeRole</key><string>Editor</string>
      <key>CFBundleTypeExtensions</key><array><string>bib</string><string>toml</string></array>
      <key>LSHandlerRank</key><string>Alternate</string>
    </dict>
  </array>
`;

/** The property list of an app, with what it says of the files it opens (`types`). */
function propertyList(app, types) {
  return `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleExecutable</key><string>decker-${app.id}</string>
  <key>CFBundleIconFile</key><string>icon.icns</string>
  <key>CFBundleIdentifier</key><string>org.decker.${app.id}</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>${app.name}</string>
  <key>CFBundleDisplayName</key><string>${app.name}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${version()}</string>
  <key>CFBundleVersion</key><string>${version()}</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>LSMinimumSystemVersion</key><string>10.15</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
${types}</dict>
</plist>
`;
}

/** The Info.plist of an app: the facts macOS reads about it (name, program, icon, version).
 *  `NSHighResolutionCapable` is for sharp text on Retina screens. Document types: Write
 *  owns `.dkw`, Stage owns `.dks`, Talk opens `.dks` as a viewer, and all three accept
 *  folders. decker Library opens `.bib` and `.toml` files as an alternative: it is offered under
 *  "Open With" and takes no file over. macOS hands a document to an app in a message, not on its
 *  command line: see kit/crates/decker/src/handed.rs. */
function infoPlist(app) {
  if (app.id === "library") return propertyList(app, LIBRARY_TYPES);
  const own = { write: ["dkw", "decker document", "org.decker.write-document", "Owner"], stage: ["dks", "decker presentation", "org.decker.stage-presentation", "Owner"], talk: ["dks", "decker presentation", "org.decker.stage-presentation", "Viewer"] }[app.id];
  const [ending, name, uti, role] = own;
  return propertyList(
    app,
    `  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key><string>${name}</string>
      <key>CFBundleTypeRole</key><string>${role === "Owner" ? "Editor" : "Viewer"}</string>
      <key>LSItemContentTypes</key><array><string>${uti}</string></array>
      <key>LSHandlerRank</key><string>${role}</string>
    </dict>
    <dict>
      <key>CFBundleTypeName</key><string>Folder</string>
      <key>CFBundleTypeRole</key><string>Editor</string>
      <key>LSItemContentTypes</key><array><string>public.folder</string></array>
      <key>LSHandlerRank</key><string>Alternate</string>
    </dict>
  </array>
  <key>UTExportedTypeDeclarations</key>
  <array>
    <dict>
      <key>UTTypeIdentifier</key><string>${uti}</string>
      <key>UTTypeDescription</key><string>${name}</string>
      <key>UTTypeConformsTo</key><array><string>public.data</string><string>public.zip-archive</string></array>
      <key>UTTypeTagSpecification</key>
      <dict><key>public.filename-extension</key><array><string>${ending}</string></array></dict>
    </dict>
  </array>
`,
  );
}

/** Makes `<disk>/<name>.app` for one app. */
function makeApp(disk, app) {
  const contents = join(disk, `${app.name}.app`, "Contents");
  mkdirSync(join(contents, "MacOS"), { recursive: true });
  mkdirSync(join(contents, "Resources"), { recursive: true });
  writeFileSync(join(contents, "Info.plist"), infoPlist(app));
  const own = join(contents, "MacOS", `decker-${app.id}`);
  run("cc", ["-Os", "-Wall", "-mmacosx-version-min=10.15", "-o", own, join(kit, "crates", "decker-mac", "launcher.c")]);
  copyFileSync(icon(app, "icon.icns"), join(contents, "Resources", "icon.icns"));
  copyPythonPackage(join(contents, "Resources", "python"));
  // Once for the four, as the library is.
  if (app.id === "write") carryPython(join(contents, "Resources"));
  return contents;
}

/** How many bytes the files of a folder hold, in all (a link counts as itself). */
function bytesIn(folder) {
  const entries = readdirSync(folder, { withFileTypes: true });
  return entries.reduce((sum, entry) => {
    const path = join(folder, entry.name);
    return sum + (entry.isDirectory() ? bytesIn(path) : lstatSync(path).size);
  }, 0);
}

/** Builds the disk image; gives the path of the .dmg file. */
export async function pack() {
  // The folder that becomes the contents of the disk image.
  const disk = freshFolder("macos", "disk");
  for (const app of apps) makeApp(disk, app);
  const shared = join(disk, "decker Write.app", "Contents", "Frameworks", "libdecker_mac.dylib");
  mkdirSync(join(shared, ".."));
  copyFileSync(join(target, "release", "libdecker_mac.dylib"), shared);
  symlinkSync("decker-write", join(disk, "decker Write.app", "Contents", "MacOS", "decker"));
  // A shortcut to Applications in the disk window, to drag the apps onto.
  symlinkSync("/Applications", join(disk, "Applications"));
  for (const file of notices) copyFileSync(file, join(disk, basename(file)));
  // An "ad hoc" signature (no developer account): the system then sees each bundle as one
  // whole. It does not make the app trusted; see the first-run steps in installer.md. The library
  // first, since the signature of the bundle that holds it covers it.
  const sign = (path) => run("codesign", ["--force", "--sign", "-", path]);
  sign(shared);
  for (const app of apps) sign(join(disk, `${app.name}.app`));
  const file = join(out, `decker-${version()}.dmg`);
  // The size is given: `hdiutil` guesses it from the folder, and guessed too little ("No space
  // left on device" while it copied the last app).
  const size = `${Math.ceil((bytesIn(disk) * 1.2) / 2 ** 20) + 40}m`;
  run("hdiutil", ["create", "-size", size, "-volname", `decker ${version()}`, "-srcfolder", disk, "-ov", "-format", "UDZO", file]);
  return file;
}
