// Windows: one installer, `decker-<version>-setup.exe`, made with NSIS from `windows.nsi`.
//
// This file lays the files out in a "staging" folder (what will be in the install folder: the
// program and the small one of the terminal, the icons, the Python package, the notices) and runs
// `makensis` on the script.
// Run from PowerShell or an Anaconda Prompt; nothing here needs a Unix shell.
//
// Run by CI at each push (.github/workflows/kit.yml). See docs/dev/installer.md, "First test on Windows".

import { copyFileSync, existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { load } from "../apps/words/load.mjs";
import { files } from "../apps/words/translations.mjs";
import { carryPython } from "./python.mjs";
import { apps, copyPythonPackage, fail, freshFolder, icon, kit, notices, out, program, run, target, version } from "./common.mjs";
import { languageFile } from "./languages.mjs";

/** Where `makensis.exe` may be, in order: the variable MAKENSIS, the PATH, the active conda
 *  environment (conda-forge's `nsis` package of conda/environment-windows.yml does not put it
 *  on the PATH), the usual install folders of NSIS, and the copy Tauri's own bundler downloads
 *  the first time it makes a Windows installer. Gives the first that exists. */
function findMakensis() {
  const folders = [process.env["ProgramFiles(x86)"], process.env.ProgramFiles, process.env.LOCALAPPDATA && join(process.env.LOCALAPPDATA, "tauri")];
  const known = folders.filter(Boolean).flatMap((folder) => [join(folder, "NSIS", "makensis.exe")]);
  const onPath = (process.env.PATH ?? "").split(";").filter(Boolean).map((folder) => join(folder, "makensis.exe"));
  const conda = process.env.CONDA_PREFIX ? findBelow(process.env.CONDA_PREFIX, "makensis.exe", 3) : null;
  const found = [process.env.MAKENSIS, ...onPath, conda, ...known].filter(Boolean).find((path) => existsSync(path));
  if (!found) {
    fail(
      "makensis.exe (NSIS 3) was not found. Install it (`winget install NSIS.NSIS`, or the installer of " +
        "https://nsis.sourceforge.io/Download), then open a new terminal; or set MAKENSIS to the full path of makensis.exe.",
    );
  }
  return found;
}

/** The first file of that name in a folder or its sub-folders, `depth` levels down at most;
 *  `null` when there is none. Folders that cannot be read are passed over. */
function findBelow(folder, name, depth) {
  let entries;
  try {
    entries = readdirSync(folder, { withFileTypes: true });
  } catch {
    return null;
  }
  const here = entries.find((entry) => entry.isFile() && entry.name.toLowerCase() === name.toLowerCase());
  if (here) return join(folder, here.name);
  if (depth === 0) return null;
  for (const entry of entries.filter((entry) => entry.isDirectory())) {
    const found = findBelow(join(folder, entry.name), name, depth - 1);
    if (found) return found;
  }
  return null;
}

/** The file `WebView2Loader.dll`, when the program needs it beside it; `null` when not.
 *  The apps show their pages with Microsoft's WebView2. A program built with the Microsoft
 *  toolchain carries the small "loader" of WebView2 inside itself; one built with the GNU
 *  toolchain cannot, and looks for `WebView2Loader.dll` in its own folder when it starts
 *  ("WebView2Loader.dll est introuvable" without it). The build leaves that file beside the
 *  programs, or in the build folder of the `webview2-com-sys` crate. */
function webviewLoader() {
  const beside = join(target, "release", "WebView2Loader.dll");
  if (existsSync(beside)) return beside;
  const builds = join(target, "release", "build");
  if (!existsSync(builds)) return null;
  for (const folder of readdirSync(builds).filter((name) => name.startsWith("webview2-com-sys-"))) {
    const inside = join(builds, folder, "out", "x64", "WebView2Loader.dll");
    if (existsSync(inside)) return inside;
  }
  return null;
}

/** Writes the languages of the installer in a file for windows.nsi; gives its path. */
async function writeLanguages(makensis, script) {
  const [{ readPo }] = await load("po.ts");
  const translations = Object.fromEntries(files().map(({ language, path }) => [language, readPo(readFileSync(path, "utf8"))]));
  // Beside makensis.exe, or above it when it is in a folder `Bin`, as conda has it.
  const folders = [dirname(makensis), dirname(dirname(makensis))].map((folder) => join(folder, "Contrib", "Language files"));
  const folder = folders.find((one) => existsSync(one));
  if (!folder) fail(`The language files of NSIS were not found: ${folders.join(" or ")}.`);
  const file = join(freshFolder("windows", "languages"), "languages.nsh");
  // NSIS tells UTF-8 by the mark at the start of a file.
  writeFileSync(file, `\ufeff${languageFile(readFileSync(script, "utf8"), translations, (language) => existsSync(join(folder, `${language}.nlf`)))}`);
  return file;
}

/** Builds the installer; gives the path of the .exe file. */
export async function pack() {
  const makensis = findMakensis();
  const stage = freshFolder("windows", "stage");
  // The program that is every app and the command line has windows: `deckerw.exe`. The one named
  // `decker.exe`, which a terminal finds, is small and hands it the commands
  // (kit/crates/decker-terminal says why there are two). They find the Python package at `python\`
  // beside them (decker-host/src/macros/python.rs).
  copyFileSync(program("decker"), join(stage, "deckerw.exe"));
  copyFileSync(program("decker-terminal"), join(stage, "decker.exe"));
  // One program has one icon inside: those of the entries in the Start menu and of the files are apart.
  for (const app of apps) {
    if (!app.entries) copyFileSync(icon(app, "icon.ico"), join(stage, `${app.id}.ico`));
    for (const { word } of app.entries ?? []) copyFileSync(icon(app, `${word}.ico`), join(stage, `${word}.ico`));
  }
  const loader = webviewLoader();
  if (loader) {
    copyFileSync(loader, join(stage, "WebView2Loader.dll"));
    console.log(`with ${loader}`);
  } else {
    console.log("no WebView2Loader.dll found in the build: fine with the Microsoft toolchain, not with the GNU one");
  }
  copyPythonPackage(join(stage, "python"));
  carryPython(stage);
  for (const file of notices) copyFileSync(file, join(stage, basename(file)));
  const script = join(kit, "installer", "windows.nsi");
  const languages = await writeLanguages(makensis, script);
  const file = join(out, `decker-${version()}-setup.exe`);
  run(makensis, [
    "-V2", // only warnings and errors, not every file
    `-DVERSION=${version()}`,
    `-DSTAGING=${stage}`,
    `-DOUT=${file}`,
    `-DICON=${icon(apps[0], "icon.ico")}`,
    `-DLANGUAGES=${languages}`,
    script,
  ]);
  return file;
}
