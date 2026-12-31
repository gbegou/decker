// What every platform's installer script shares: where things are, the version, the build
// of the program, and the folder of files to be installed ("staging").
//
// Used by build.mjs (the entry point), linux.mjs, windows.mjs and macos.mjs.
// Plain Node (22 or newer), no packages to install, no Unix shell: runs the same on Windows.

import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

/** The `kit/` folder (this file is in `kit/installer/`). */
export const kit = resolve(dirname(fileURLToPath(import.meta.url)), "..");

/** The repository root, one level above `kit/`: the license files are there. */
export const root = resolve(kit, "..");

/** Cargo's `target` folder (the same one `cargo` uses, so the build is shared). */
export const target = process.env.CARGO_TARGET_DIR ? resolve(process.env.CARGO_TARGET_DIR) : join(kit, "target");

/** Where the finished installer is written, and the work folders of the scripts. */
export const out = join(target, "installer");

/** The four apps, all in the one program: `id` is the word that starts one (`decker write`) and the
 *  folder of its icons. `entries` are its entries in the menu of the system when there is more than
 *  one: a name, the word that follows `library`, which is also the name of the icon
 *  (`icons/library/<word>.png` and `.ico`). */
export const apps = [
  { id: "write", name: "decker Write", text: "Write documents" },
  { id: "stage", name: "decker Stage", text: "Create presentations" },
  { id: "talk", name: "decker Talk", text: "Present talks" },
  {
    id: "library",
    name: "decker Library",
    text: "Manage bibliographies and notations",
    entries: [
      { name: "decker Bibliography", word: "bibliography", text: "Manage bibliographies" },
      { name: "decker Notations", word: "notations", text: "Manage symbols and acronyms" },
    ],
  },
];

/** The path of an icon of an app. They are made by `branding/install_icons.py`, but for decker
 *  Library's. */
export const icon = (app, file) => join(kit, "crates", "decker", "icons", app.id, file);

/** Whether this computer is Windows (programs end in `.exe` there). */
export const windows = process.platform === "win32";

/** The version of the whole: `version` under `[workspace.package]` in `kit/Cargo.toml`.
 *  `tauri.conf.json` has no version of its own, so Tauri takes this one too. */
export function version() {
  const text = readFileSync(join(kit, "Cargo.toml"), "utf8");
  const section = text.slice(text.indexOf("[workspace.package]"));
  const found = /^version\s*=\s*"(\d+\.\d+\.\d+)"/m.exec(section);
  if (!found) fail("kit/Cargo.toml: no `version = \"x.y.z\"` under [workspace.package]");
  return found[1];
}

/** Stops with a message (and a failing exit code). */
export function fail(message) {
  console.error(`\ninstaller: ${message}`);
  process.exit(1);
}

/** Runs a program and waits; stops the whole script if it fails.
 *  `command` is the program, `args` a list (no quoting needed: nothing goes through a shell). */
export function run(command, args, options = {}) {
  console.log(`\n$ ${command} ${args.join(" ")}`);
  const done = spawnSync(command, args, { stdio: "inherit", ...options });
  if (done.error) fail(`cannot start \`${command}\`: ${done.error.message}`);
  if (done.status !== 0) fail(`\`${command}\` failed (exit code ${done.status})`);
}

/** On Windows, says which kind of Rust builds, since the two kinds fail differently.
 *  `gnu` (links with MinGW; the no-admin setup of conda/environment-windows.yml, helped by the
 *  repository's `.cargo/config.toml`) and `msvc` (links with Visual Studio's tools) both work;
 *  knowing which one ran is the first thing needed to read a failure. */
function checkToolchain() {
  if (!windows) return;
  const asked = spawnSync("rustc", ["-vV"], { cwd: kit, encoding: "utf8" });
  const host = /^host: (.*)$/m.exec(asked.stdout ?? "")?.[1]?.trim();
  console.log(`Rust builds for ${host ?? "an unknown host (is rustc on the PATH?)"}`);
}

/** Builds the program in release mode, with the pages of the apps inside (`custom-protocol`; the
 *  pages come from `npm run build`, which `npm run installer` runs first). On Windows also the small
 *  one a terminal starts; on a Mac it is a library (kit/crates/decker-mac). Cargo does nothing when
 *  they are up to date. */
export function buildPrograms() {
  checkToolchain();
  const wanted = {
    win32: ["-p", "decker", "-p", "decker-terminal", "--features", "decker/custom-protocol"],
    darwin: ["-p", "decker-mac", "--features", "decker-mac/custom-protocol"],
  };
  const usual = ["-p", "decker", "--features", "decker/custom-protocol"];
  run("cargo", ["build", "--release", ...(wanted[process.platform] ?? usual)], { cwd: kit });
}

/** The path of a program Cargo built (`name` without `.exe`). Stops if it is missing. */
export function program(name) {
  const path = join(target, "release", windows ? `${name}.exe` : name);
  if (!existsSync(path)) fail(`${path} is missing: did the build fail?`);
  return path;
}

/** Empties and makes a folder, to put files to be installed in. */
export function freshFolder(...parts) {
  const folder = join(out, ...parts);
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });
  return folder;
}

/** Copies the Python package (`kit/python/decker_kit`) to `<folder>/decker_kit`, without the caches
 *  Python writes while the tests run. This is the one shared resource: the macros of Write
 *  and Stage import it (`decker-host/src/macros/python.rs` knows where to look). */
export function copyPythonPackage(folder) {
  cpSync(join(kit, "python", "decker_kit"), join(folder, "decker_kit"), {
    recursive: true,
    filter: (path) => !/__pycache__|\.pyc$/.test(path),
  });
}

/** The notices of everything carried that is not decker's own, written by build.mjs before
 *  the packaging (`third-party-notices.mjs`): the license texts of the crates, the Typst
 *  packages, the dictionaries and the JavaScript of the pages. */
export const noticesFile = join(out, "THIRD-PARTY-NOTICES.txt");

/** The texts to install beside the programs: the two licenses and the third-party notices. */
export const notices = [
  join(root, "LICENSE-MIT"),
  join(root, "LICENSE-APACHE"),
  join(root, "docs", "dev", "third-party.md"),
  noticesFile,
];
