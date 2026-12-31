// Linux: one Debian package, `decker_<version>_<arch>.deb`, for Debian, Ubuntu, Mint...
//
// What it installs (all under /usr, so that `apt remove decker` takes it all away):
//   /usr/bin/decker                                             the program (on the PATH)
//   /usr/bin/decker-write, -stage, -talk, -library              links to it: its name says the app
//   /usr/lib/decker/python/decker_kit/                              the Python package, once
//   /usr/share/applications/decker-<app>.desktop                a menu entry per app, two for
//                                                              decker Library
//   /usr/share/mime/packages/decker.xml                         the .dkw and .dks file types
//   /usr/share/icons/hicolor/<size>/apps/decker-<app>.png       its icon
//   /usr/share/doc/decker/                                      licenses and notices
// Needs `dpkg-deb`, which every Debian-family system has. Other systems (Fedora, Arch):
// build an AppImage or rpm later; not done (docs/dev/installer.md says why).

import { chmodSync, copyFileSync, lstatSync, mkdirSync, readdirSync, symlinkSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { spawnSync } from "node:child_process";
import { carryPython } from "./python.mjs";
import { apps, copyPythonPackage, fail, freshFolder, icon, notices, out, program, run, version } from "./common.mjs";

/** The menu category of each app (the freedesktop menu specification's names). */
const categories = { write: "Office;WordProcessor;", stage: "Office;Presentation;", talk: "Office;Presentation;", library: "Office;Database;" };

/** Puts a file in the package root, creating its folders; `mode` is the permissions (octal). */
function put(root, from, to, mode) {
  const path = join(root, to);
  mkdirSync(join(path, ".."), { recursive: true, mode: 0o755 });
  copyFileSync(from, path);
  chmodSync(path, mode);
}

/** Writes a text file in the package root. */
function text(root, to, content, mode = 0o644) {
  const path = join(root, to);
  mkdirSync(join(path, ".."), { recursive: true, mode: 0o755 });
  writeFileSync(path, content);
  chmodSync(path, mode);
}

/** The file types of decker, for the shared mime database: a document is `*.dkw`, a
 *  presentation `*.dks` (both zip files inside, and the type says which app they are for). */
const mimeTypes = `<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/vnd.decker.write">
    <comment>decker document</comment>
    <glob pattern="*.dkw"/>
    <icon name="decker-write"/>
  </mime-type>
  <mime-type type="application/vnd.decker.stage">
    <comment>decker presentation</comment>
    <glob pattern="*.dks"/>
    <icon name="decker-stage"/>
  </mime-type>
</mime-info>
`;

/** What each app opens: its own file type, and folders (a document may be a folder). Talk
 *  presents what Stage makes. */
const mimes = {
  write: "application/vnd.decker.write;inode/directory;",
  stage: "application/vnd.decker.stage;inode/directory;",
  talk: "application/vnd.decker.stage;inode/directory;",
};

/** The menu entry of an app. `%f` is the folder or file the file manager hands over ("Open
 *  with"); `inode/directory` makes the entry appear for folders, which is what a decker
 *  document or presentation is. `StartupWMClass` ties the window to this entry (its icon):
 *  the name is given to the desktop by `kit/crates/decker/src/identity.rs`. */
function desktopEntry(app) {
  return `[Desktop Entry]
Type=Application
Name=${app.name}
Comment=${app.text}
Exec=decker ${app.id} %f
Icon=decker-${app.id}
Terminal=false
Categories=${categories[app.id]}
MimeType=${mimes[app.id]}
StartupWMClass=decker-${app.id}
`;
}

/** A menu entry of decker Library, which has two: its bibliography and its notations. It names
 *  no file type: where no program is set for `.bib` files, a desktop takes the first that names
 *  them, and decker must not take them over from a text editor. `%f` keeps it in the list of
 *  "Open with". */
function libraryEntry(app, entry) {
  return `[Desktop Entry]
Type=Application
Name=${entry.name}
Comment=${entry.text}
Exec=decker ${app.id} ${entry.word} %f
Icon=decker-${entry.word}
Terminal=false
Categories=${categories[app.id]}
StartupWMClass=decker-${app.id}
`;
}

/** Lays the files out as they will be on the disk after installation. */
function stage(root) {
  put(root, program("decker"), join("usr", "bin", "decker"), 0o755);
  for (const app of apps) symlinkSync("decker", join(root, "usr", "bin", `decker-${app.id}`));
  copyPythonPackage(join(root, "usr", "lib", "decker", "python"));
  carryPython(join(root, "usr", "lib", "decker"));
  text(root, join("usr", "share", "mime", "packages", "decker.xml"), mimeTypes);
  for (const app of apps) {
    if (app.entries) {
      for (const entry of app.entries) {
        text(root, join("usr", "share", "applications", `decker-${entry.word}.desktop`), libraryEntry(app, entry));
        put(root, icon(app, `${entry.word}.png`), join("usr", "share", "icons", "hicolor", "512x512", "apps", `decker-${entry.word}.png`), 0o644);
      }
      continue;
    }
    text(root, join("usr", "share", "applications", `decker-${app.id}.desktop`), desktopEntry(app));
    // The sizes the icon files have: 32, 128, 256 (the "@2x" file) and 512.
    for (const [size, file] of [[32, "32x32.png"], [128, "128x128.png"], [256, "128x128@2x.png"], [512, "icon.png"]]) {
      put(root, icon(app, file), join("usr", "share", "icons", "hicolor", `${size}x${size}`, "apps", `decker-${app.id}.png`), 0o644);
    }
  }
  for (const file of notices) put(root, file, join("usr", "share", "doc", "decker", basename(file)), 0o644);
  text(root, join("usr", "share", "doc", "decker", "copyright"),
    "decker is licensed under either of the MIT license (LICENSE-MIT) or the Apache license 2.0\n" +
    "(LICENSE-APACHE), at your option; both texts are in this folder. What decker carries from\n" +
    "other authors is listed in third-party.md.\n");
}

/** The size in kilobytes of everything under a folder (the package's "Installed-Size"); a link
 *  counts as itself. */
function kilobytes(folder) {
  let bytes = 0;
  for (const entry of readdirSync(folder, { withFileTypes: true })) {
    const path = join(folder, entry.name);
    bytes += entry.isDirectory() ? kilobytes(path) * 1024 : lstatSync(path).size;
  }
  return Math.ceil(bytes / 1024);
}

/** The `DEBIAN/control` file: the package's name, version and what it needs. */
function control(arch, size) {
  return `Package: decker
Version: ${version()}
Architecture: ${arch}
Maintainer: The decker authors <noreply@decker.invalid>
Section: editors
Priority: optional
Installed-Size: ${size}
Depends: libwebkit2gtk-4.1-0, libgtk-3-0
Recommends: python3 (>= 3.10)
Homepage: https://github.com/gbegou/decker
Description: decker Write, Stage, Talk and Library, and the decker command
 Write documents (Write), make slides (Stage), present them (Talk), keep
 references and notations (Library), with the
 \`decker\` command to typeset and convert them. Macros need Python 3.10 or newer.
`;
}

/** The script run after the package is removed: Python writes `__pycache__` folders into
 *  /usr/lib/decker when run as root, and the package manager does not know them, so they
 *  are deleted here. The person's own files (their documents, their config) are never touched. */
const postrm = `#!/bin/sh
set -e
if [ "$1" = "remove" ] || [ "$1" = "purge" ]; then
  rm -rf /usr/lib/decker
fi
`;

/** Builds the package; gives the path of the .deb file. */
export async function pack() {
  const arch = spawnSync("dpkg", ["--print-architecture"], { encoding: "utf8" }).stdout?.trim();
  if (!arch) fail("`dpkg` was not found: this packaging is for Debian, Ubuntu and their relatives");
  const root = freshFolder("linux", "root");
  stage(root);
  text(root, "DEBIAN/control", control(arch, kilobytes(root)));
  text(root, "DEBIAN/postrm", postrm, 0o755);
  const file = join(out, `decker_${version()}_${arch}.deb`);
  // `--root-owner-group`: the files belong to root in the package, whoever builds it.
  run("dpkg-deb", ["--root-owner-group", "-Zxz", "--build", root, file]);
  return file;
}
