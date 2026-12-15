// What every platform's installer script shares: where things are, the version, the build
// of the programs, and the folder of files to be installed ("staging").
//
// Used by build.mjs (the entry point), linux.mjs, windows.mjs and macos.mjs.
// Plain Node (22 or newer), no packages to install, no Unix shell: runs the same on Windows.

import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

/** The `kit/` folder (this file is in `kit/installer/`). */
export const kit = resolve(dirname(fileURLToPath(import.meta.url)), "..");

/** The repository root, one level above `kit/`: the licence files are there. */
export const root = resolve(kit, "..");

/** Cargo's `target` folder (the same one `cargo` uses, so the build is shared). */
export const target = process.env.CARGO_TARGET_DIR ? resolve(process.env.CARGO_TARGET_DIR) : join(kit, "target");

/** Where the finished installer is written, and the work folders of the scripts. */
export const out = join(target, "installer");

/** The three apps: `bin` is the program Cargo builds (`kit/apps/<id>/src-tauri`), `macros` is
 *  whether the app runs macros and so needs the Python package. */
export const apps = [
  { id: "write", name: "decker Write", bin: "decker-write", macros: true, text: "Write documents" },
  { id: "stage", name: "decker Stage", bin: "decker-stage", macros: true, text: "Make slides" },
  { id: "talk", name: "decker Talk", bin: "decker-talk", macros: false, text: "Present a talk" },
];

/** Whether this computer is Windows (programs end in `.exe` there). */
export const windows = process.platform === "win32";

/** The version of the whole: `version` under `[workspace.package]` in `kit/Cargo.toml`.
 *  The three `tauri.conf.json` have no version of their own, so Tauri takes this one too. */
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

/** On Windows, stops early when Rust is not the Microsoft (MSVC) toolchain.
 *  Rust comes in two kinds there: `msvc` (links with Visual Studio's tools) and `gnu` (links
 *  with MinGW). decker is built with `msvc`; with `gnu` the build fails after many minutes with
 *  "undefined reference" errors, so it is better to say so before starting. */
function checkToolchain() {
  if (!windows) return;
  const asked = spawnSync("rustc", ["-vV"], { cwd: kit, encoding: "utf8" });
  const host = /^host: (.*)$/m.exec(asked.stdout ?? "")?.[1]?.trim();
  if (host && !host.endsWith("-msvc")) {
    fail(
      `Rust builds for "${host}", but decker needs the Microsoft toolchain. Run\n` +
        "    rustup default stable-x86_64-pc-windows-msvc\n" +
        "(with the Visual Studio Build Tools, workload \"Desktop development with C++\", installed), check that\n" +
        "`where.exe rustc` shows the one of rustup (in .cargo\\bin) first, then run this again.",
    );
  }
}

/** Builds the four programs in release mode: the command line and the three apps, with their
 *  pages inside (`custom-protocol`; the pages come from `npm run build`, which
 *  `npm run installer` runs first). Cargo does nothing when they are up to date. */
export function buildPrograms() {
  checkToolchain();
  const features = apps.map((app) => `${app.bin}/custom-protocol`).join(",");
  const packages = ["decker-cli", ...apps.map((app) => app.bin)].flatMap((name) => ["-p", name]);
  run("cargo", ["build", "--release", ...packages, "--features", features], { cwd: kit });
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

/** Copies the Python package (`kit/python/decker`) to `<folder>/decker`, without the caches
 *  Python writes while the tests run. This is the one shared resource: the macros of Write
 *  and Stage import it (`decker-host/src/macros/python.rs` knows where to look). */
export function copyPythonPackage(folder) {
  cpSync(join(kit, "python", "decker"), join(folder, "decker"), {
    recursive: true,
    filter: (path) => !/__pycache__|\.pyc$/.test(path),
  });
}

/** The texts to install beside the programs: the two licences and the third-party notices. */
export const notices = [
  join(root, "LICENSE-MIT"),
  join(root, "LICENSE-APACHE"),
  join(root, "docs", "dev", "third-party.md"),
];
