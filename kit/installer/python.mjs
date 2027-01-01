// decker's own Python as a smaller file of ours, for an installer that carries it or for a server of ours.
//
// Nothing of this is needed for decker to have a Python: by default it gets the file that python-build-standalone
// publishes, from the address in kit/crates/decker-host/src/macros/python-runtime.json, at a click of the person
// (component.rs). Here the same file is fetched and packed without what a macro never uses, half as large.
//
// What is asked for is said in the environment:
//
//   (nothing)                     decker gets the published file: no installer of ours has a Python inside
//   DECKER_PACKAGE_PYTHON=carry   the installer carries the smaller file, so that macros run without a network
//   DECKER_PACKAGE_PYTHON=offer   decker gets the smaller file from DECKER_PYTHON_URL, the folder of a release
//
// `carry` with DECKER_PYTHON_URL does both. On its own, `node python.mjs` makes the file and prints what decker is told;
// with `--beside <folder>` it puts both in the folder of a program, to try `carry` without making an installer.
// DECKER_PYTHON_FROM=<folder> takes a Python already there in place of the download: for a computer that cannot reach GitHub.
//
// Why python-build-standalone: one source for the three systems, the same layout on each, and pip inside. python.org has
// a smaller package to embed, but only for Windows, without pip, and it ignores PYTHONPATH, which is how a macro finds
// `decker_kit`.

import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fail, freshFolder, kit, out, root, run, windows } from "./common.mjs";

/** The version of Python, the day of its build, its files with their SHA-256: the list that decker itself has. */
const published = JSON.parse(readFileSync(join(kit, "crates", "decker-host", "src", "macros", "python-runtime.json"), "utf8"));
const { version: PYTHON, build: BUILD, releases: RELEASES } = published;

/** A number to raise when what is packed changes (pack_python.py). */
const PACKING = 1;

/** The names in that list of the systems and processors of Node. */
const NAMES = { win32: "windows", darwin: "macos", linux: "linux", x64: "x86_64", arm64: "aarch64" };

/** What an installer that carries it calls the file. */
const CARRIED = "python-runtime.zip";

/** Where the file waits for the packagers; there only while an installer that carries it is made. */
const waiting = join(out, "carried", CARRIED);

const sha256 = (file) => createHash("sha256").update(readFileSync(file)).digest("hex");

/** Fetches the build for this computer, checks it, unpacks it; gives its folder. */
async function fetched() {
  const { system, sha256: expected } = published.files[`${NAMES[process.platform]}-${NAMES[process.arch]}`] ?? fail(`no Python for ${process.platform} ${process.arch}`);
  const name = `cpython-${PYTHON}+${BUILD}-${system}-install_only_stripped.tar.gz`;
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

if (process.argv[1] && basename(process.argv[1]) === "python.mjs") {
  const made = await makePython();
  console.log(JSON.stringify(made, null, 2));
  const [option, folder] = process.argv.slice(2);
  if (option === "--beside") {
    copyFileSync(made.file, join(folder, CARRIED));
    // An address of this computer: decker takes no other from its environment. Nothing is there, and nothing asks.
    writeFileSync(join(folder, "python-runtime.json"), JSON.stringify({ ...made.component, url: "http://127.0.0.1:1/" }));
  }
}
