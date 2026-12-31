// decker's own Python: the zip file that decker gets for a person who has none (kit/crates/decker-host/src/macros/component.rs).
//
// It is made from python-build-standalone, the builds that uv and others install: one source for the three systems, the
// same layout on each, and pip inside. python.org has a smaller package to embed, but only for Windows, without pip,
// and it ignores PYTHONPATH, which is how a macro finds `decker_kit`.
//
// What is asked for is said in the environment:
//
//   DECKER_PACKAGE_PYTHON=carry   the installer carries the file, so that macros run without a network
//   DECKER_PACKAGE_PYTHON=offer   decker fetches it from DECKER_PYTHON_URL, the folder of a release, at a click
//   (nothing)                     decker offers none, as before
//
// `carry` with DECKER_PYTHON_URL does both. On its own, `node python.mjs` makes the file and prints what decker is told.
// DECKER_PYTHON_FROM=<folder> takes a Python already there in place of the download: for a computer that cannot reach GitHub.

import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fail, freshFolder, kit, out, root, run, windows } from "./common.mjs";

/** The version of Python, the day of its build, and a number to raise when what is packed changes (pack_python.py). */
const PYTHON = "3.14.11";
const BUILD = "20261215";
const PACKING = 1;

/** The files and their SHA-256, from the list of that build. To take a newer Python, change the lines above and these. */
const FILES = {
  "win32-x64": ["x86_64-pc-windows-msvc", "2f672c11688b2da2978d8cdad544ae6b8260e015a913f0890b57855da0d7a69d"],
  "win32-arm64": ["aarch64-pc-windows-msvc", "4293429d2be4d04c44dfa43310d4e58a96a4c15e57209285837b92fdf5bc04a6"],
  "linux-x64": ["x86_64-unknown-linux-gnu", "af8720bd1e0d71d84f3da6cbf0d8ac93fc1bc381e868f173c880a3f134bd0b19"],
  "linux-arm64": ["aarch64-unknown-linux-gnu", "0d5e1d3b73331d78d11d2d8653f20fb6efb1ac2fac62845cd7fdd87dc2da2758"],
  "darwin-arm64": ["aarch64-apple-darwin", "31560ea435133f1f81691492e56a84471e618ce242a835eb87e24c79c57c993c"],
  "darwin-x64": ["x86_64-apple-darwin", "9e108fdb39f20ebcd1e618c3ece8d34e9b98731429e5f81729c867e94604b191"],
};

const RELEASES = "https://github.com/astral-sh/python-build-standalone/releases/download";

/** What an installer that carries it calls the file. */
const CARRIED = "python-runtime.zip";

/** Where the file waits for the packagers; there only while an installer that carries it is made. */
const waiting = join(out, "carried", CARRIED);

const sha256 = (file) => createHash("sha256").update(readFileSync(file)).digest("hex");

/** Fetches the build for this computer, checks it, unpacks it; gives its folder. */
async function fetched() {
  const [triple, expected] = FILES[`${process.platform}-${process.arch}`] ?? fail(`no Python for ${process.platform} ${process.arch}`);
  const name = `cpython-${PYTHON}+${BUILD}-${triple}-install_only_stripped.tar.gz`;
  const kept = join(out, "downloads", name);
  if (!existsSync(kept) || sha256(kept) !== expected) {
    const address = `${RELEASES}/${BUILD}/${encodeURIComponent(name)}`;
    console.log(`\nfetching ${address}`);
    const answer = await fetch(address);
    if (!answer.ok) fail(`${address}: answer ${answer.status}`);
    mkdirSync(join(out, "downloads"), { recursive: true });
    writeFileSync(kept, Buffer.from(await answer.arrayBuffer()));
    const found = sha256(kept);
    if (found !== expected) {
      rmSync(kept);
      fail(`${name} is not the file expected: its SHA-256 is ${found}`);
    }
  }
  const folder = freshFolder("python", "whole");
  copyFileSync(kept, join(folder, "python.tar.gz"));
  // Named without a path: the `tar` of Git for Windows takes `C:` for the name of a computer.
  run("tar", ["-xzf", "python.tar.gz"], { cwd: folder });
  return join(folder, "python");
}

/** The program of the Python in a folder. */
const programIn = (folder) => (windows ? join(folder, "python.exe") : join(folder, "bin", "python3"));

/** Makes the zip file; gives its path and what decker is told of it. */
export async function makePython() {
  const whole = process.env.DECKER_PYTHON_FROM || (await fetched());
  const version = process.env.DECKER_PYTHON_FROM ? "" : `${PYTHON}+${BUILD}.${PACKING}`;
  const work = freshFolder("python", "small");
  const file = join(out, "python", `decker-python-${process.platform}-${process.arch}.zip`);
  // The Python packs itself: nothing else is needed on the computer that makes the installer.
  run(programIn(whole), ["-I", join(kit, "installer", "pack_python.py"), whole, work, file, join(root, "LICENSE-APACHE"), version]);
  const said = readFileSync(join(work, "VERSION"), "utf8").trim();
  const named = join(out, "python", `decker-python-${said}-${process.platform}-${process.arch}.zip`);
  copyFileSync(file, named);
  rmSync(file);
  const base = process.env.DECKER_PYTHON_URL?.replace(/\/*$/, "/") ?? "";
  if (base && !base.startsWith("https://")) fail("DECKER_PYTHON_URL must start with https://");
  const url = base ? base + encodeURIComponent(basename(named)) : "";
  return { file: named, component: { version: said, url, sha256: sha256(named), size: statSync(named).size } };
}

/**
 * Makes decker's own Python when it is asked for, and writes what the program must know of it in the environment of
 * the build. Gives the function that puts the file in the installer, `null` when that does not carry it.
 */
export async function preparePython() {
  rmSync(waiting, { force: true });
  const mode = process.env.DECKER_PACKAGE_PYTHON ?? "";
  if (!mode) return null;
  if (!["carry", "offer"].includes(mode)) fail(`DECKER_PACKAGE_PYTHON is "${mode}": carry or offer`);
  const { file, component } = await makePython();
  if (mode === "offer" && !component.url) fail("DECKER_PACKAGE_PYTHON=offer needs DECKER_PYTHON_URL, the folder it is published in");
  // Read by rustc: `option_env!` in component.rs.
  process.env.DECKER_BUILT_PYTHON_COMPONENT = JSON.stringify(component);
  console.log(`decker's own Python: ${file}, ${(component.size / 1e6).toFixed(1)} MB`);
  if (mode === "offer") return null;
  return () => {
    mkdirSync(join(out, "carried"), { recursive: true });
    copyFileSync(file, waiting);
  };
}

/** Copies the file in a folder of what is installed, when this installer carries it. */
export function carryPython(folder) {
  if (!existsSync(waiting)) return;
  mkdirSync(folder, { recursive: true });
  copyFileSync(waiting, join(folder, CARRIED));
}

if (process.argv[1] && basename(process.argv[1]) === "python.mjs") console.log(JSON.stringify(await makePython(), null, 2));
