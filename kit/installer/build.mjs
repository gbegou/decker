// Builds the installer of the four apps, for the platform this runs on.
//
//   npm run installer        (in kit/apps; it first builds the pages of the apps)
//
// One program is the four apps and the `decker` command line. The steps:
//   0. when asked, make decker's own Python (python.mjs), which the program must know of;
//   1. build it in release mode (common.mjs);
//   2. gather the licenses of what it carries (third-party-notices.mjs);
//   3. lay the files out as the platform wants them and make the package (linux.mjs, windows.mjs,
//      macos.mjs);
//   4. print where the package is.
// See docs/dev/installer.md.

import { statSync } from "node:fs";
import { buildPrograms, fail, noticesFile, out, version } from "./common.mjs";
import { preparePython } from "./python.mjs";
import { writeNotices } from "./third-party-notices.mjs";

/** The script that packages for each platform (`process.platform`). */
const packagers = { linux: "./linux.mjs", win32: "./windows.mjs", darwin: "./macos.mjs" };

const packager = packagers[process.platform];
if (!packager) fail(`no installer for the platform "${process.platform}" (Linux, Windows and macOS only)`);

console.log(`decker ${version()}: installer for ${process.platform}`);
const carry = await preparePython();
buildPrograms();
// The licenses of what the programs carry, for this platform (see third-party-notices.mjs).
console.log(`notices: ${writeNotices(noticesFile)}`);
const { pack } = await import(packager);
let file = await pack();
if (carry) {
  // Made twice, to say what carrying Python costs: the owner of decker chooses from these numbers.
  const megabytes = () => (statSync(file).size / 1e6).toFixed(1);
  const without = megabytes();
  carry();
  file = await pack();
  console.log(`\nSIZE installer without Python ${without} MB, with Python ${megabytes()} MB`);
}
console.log(`\nInstaller ready: ${file}\n(work files: ${out})`);
