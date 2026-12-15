// Windows: one installer, `decker-<version>-setup.exe`, made with NSIS from `windows.nsi`.
//
// This file lays the files out in a "staging" folder (what will be in the install folder:
// the four programs, the Python package, the notices) and runs `makensis` on the script.
// Run from PowerShell or an Anaconda Prompt; nothing here needs a Unix shell.
//
// WRITTEN, NEVER RUN: see docs/dev/building.md, "First test on Windows".

import { copyFileSync, existsSync } from "node:fs";
import { basename, join } from "node:path";
import { apps, copyPythonPackage, fail, freshFolder, kit, notices, out, program, run, version } from "./common.mjs";

/** Where `makensis.exe` may be, in order: the variable MAKENSIS, the PATH, the usual install
 *  folders of NSIS, and the copy Tauri's own bundler downloads the first time it makes a
 *  Windows installer. Gives the first that exists. */
function findMakensis() {
  const folders = [process.env["ProgramFiles(x86)"], process.env.ProgramFiles, process.env.LOCALAPPDATA && join(process.env.LOCALAPPDATA, "tauri")];
  const known = folders.filter(Boolean).flatMap((folder) => [join(folder, "NSIS", "makensis.exe")]);
  const onPath = (process.env.PATH ?? "").split(";").filter(Boolean).map((folder) => join(folder, "makensis.exe"));
  const found = [process.env.MAKENSIS, ...onPath, ...known].filter(Boolean).find((path) => existsSync(path));
  if (!found) {
    fail(
      "makensis.exe (NSIS 3) was not found. Install it (`winget install NSIS.NSIS`, or the installer of " +
        "https://nsis.sourceforge.io/Download), then open a new terminal; or set MAKENSIS to the full path of makensis.exe.",
    );
  }
  return found;
}

/** Builds the installer; gives the path of the .exe file. */
export async function pack() {
  const makensis = findMakensis();
  const stage = freshFolder("windows", "stage");
  // The apps and the command line sit together: `decker.exe` finds the Python package at
  // `python\` beside it, like the apps do (decker-host/src/macros/python.rs).
  for (const name of ["decker", ...apps.map((app) => app.bin)]) {
    copyFileSync(program(name), join(stage, `${name}.exe`));
  }
  copyPythonPackage(join(stage, "python"));
  for (const file of notices) copyFileSync(file, join(stage, basename(file)));
  const file = join(out, `decker-${version()}-setup.exe`);
  run(makensis, [
    "-V2", // only warnings and errors, not every file
    `-DVERSION=${version()}`,
    `-DSTAGING=${stage}`,
    `-DOUT=${file}`,
    `-DICON=${join(kit, "apps", "write", "src-tauri", "icons", "icon.ico")}`,
    join(kit, "installer", "windows.nsi"),
  ]);
  return file;
}
