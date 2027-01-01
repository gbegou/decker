// Writes THIRD-PARTY-NOTICES.txt: the licenses of everything the installer carries that is
// not decker's own, gathered from the files the authors ship, for the platform being built.
//
//   node kit/installer/third-party-notices.mjs [file]     (build.mjs calls `writeNotices`)
//
// Why a script and not cargo-about: it needs no tool beyond Cargo and Node, runs the same on
// the three systems, and also covers what Cargo does not know of (the Typst packages, the
// dictionaries, the JavaScript compiled into the pages). What it gathers:
//
// 1. The Rust crates linked into the program (`cargo metadata` for this computer's
//    platform, from decker and the small program of the terminal on Windows, normal dependencies only): each with its
//    license expression, and the license, notice and copyright files of its package. A text
//    used by several crates is written once, with their names.
// 2. The Typst packages carried by decker-typeset (CeTZ and the others): their license files.
// 3. The spelling dictionaries: the license files beside them.
// 4. The fonts decker adds to those of Typst: the license file of each.
// 5. The npm packages compiled into the pages: the ones the lock file marks as needed at run
//    time, and Svelte's runtime, which the build compiles in although Svelte is a tool of the
//    build. Each with the license file of its package.
//
// The decision of what is allowed is cargo-deny's (kit/deny.toml); this file only collects.

import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

/** The `kit/` folder (this file is in `kit/installer/`). */
const kit = join(dirname(fileURLToPath(import.meta.url)), "..");

/** The programs the installer carries, by Cargo package: what is linked into them is listed. */
const PROGRAMS = ["decker", "decker-terminal"];

/** The names of the files of a package that hold its license or its notices. */
const LICENCE_FILE = /^(licen[cs]e|copying|notice|copyright|unlicense|ofl|authors)([-._].*)?$/i;

/**
 * License files below the top of a package, for crates that build C sources they carry into
 * the program: libgit2 (GPL-2.0 with its linking exception) and zlib. Taken when present.
 */
const BUNDLED_SOURCES = {
  "libgit2-sys": ["libgit2/COPYING"],
  "libz-sys": ["src/zlib/LICENSE"],
};

/** The npm packages Svelte's runtime imports, compiled into the pages with it. */
const SVELTE_RUNTIME = ["svelte", "clsx", "esm-env", "devalue"];

/** Runs a program and gives what it printed; stops the script when it fails. */
function output(command, args, cwd) {
  const result = spawnSync(command, args, { cwd, encoding: "utf8", maxBuffer: 256 * 1024 * 1024, shell: false });
  if (result.status !== 0) throw new Error(`${command} ${args.join(" ")} failed: ${result.stderr}`);
  return result.stdout;
}

/** The platform the programs are built for: the host of `rustc`, as Cargo names it. */
function hostTriple() {
  return /^host: (\S+)$/m.exec(output("rustc", ["-vV"], kit))?.[1] ?? "";
}

/** The license files at the top of a folder, as `{ name, text }`, sorted by name. */
function licenceFiles(folder) {
  if (!existsSync(folder)) return [];
  return readdirSync(folder)
    .filter((name) => LICENCE_FILE.test(name) && statSync(join(folder, name)).isFile())
    .sort()
    .map((name) => ({ name, text: readFileSync(join(folder, name), "utf8").replace(/\r\n/g, "\n").trim() }));
}

/** The license files of the C sources a crate carries (see `BUNDLED_SOURCES`). */
function bundledSources(found) {
  const folder = dirname(found.manifest_path);
  return (BUNDLED_SOURCES[found.name] ?? [])
    .filter((path) => existsSync(join(folder, path)))
    .map((path) => ({ name: path, text: readFileSync(join(folder, path), "utf8").replace(/\r\n/g, "\n").trim() }));
}

/**
 * The crates linked into the programs, but decker's own: `{ name, version, licence, files }`.
 * Build scripts' and tests' dependencies are left out: they are not in the programs.
 */
export function crates() {
  const args = ["metadata", "--format-version", "1", "--locked", "--filter-platform", hostTriple()];
  const metadata = JSON.parse(output("cargo", args, kit));
  const packages = new Map(metadata.packages.map((found) => [found.id, found]));
  const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
  const own = new Set(metadata.workspace_members);
  const seen = new Set();
  const waiting = metadata.packages.filter((found) => PROGRAMS.includes(found.name)).map((found) => found.id);
  while (waiting.length > 0) {
    const id = waiting.pop();
    if (seen.has(id)) continue;
    seen.add(id);
    for (const dep of nodes.get(id)?.deps ?? []) {
      // `kind: null` is a normal dependency; "build" and "dev" are not in the programs.
      if (dep.dep_kinds.some((kind) => kind.kind === null)) waiting.push(dep.pkg);
    }
  }
  return [...seen]
    .filter((id) => !own.has(id))
    .map((id) => packages.get(id))
    .map((found) => ({
      name: found.name,
      version: found.version,
      licence: found.license ?? (found.license_file ? `see ${found.license_file}` : "not given"),
      files: licenceFiles(dirname(found.manifest_path)).concat(bundledSources(found)),
    }))
    .sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
}

/** The npm packages compiled into the pages: `{ name, version, licence, files }`. */
export function npmPackages() {
  const apps = join(kit, "apps");
  const lock = JSON.parse(readFileSync(join(apps, "package-lock.json"), "utf8"));
  const found = [];
  for (const [path, entry] of Object.entries(lock.packages)) {
    if (!path.startsWith("node_modules/")) continue;
    const name = path.slice("node_modules/".length);
    // The apps' own workspaces are decker's; a package of the build alone is not shipped.
    if (name.startsWith("@decker/") || name.includes("/node_modules/")) continue;
    if ((entry.dev || entry.devOptional) && !SVELTE_RUNTIME.includes(name)) continue;
    const folder = join(apps, path);
    found.push({ name, version: entry.version, licence: entry.license ?? "not given", files: licenceFiles(folder) });
  }
  return found.sort((a, b) => a.name.localeCompare(b.name));
}

/** The license files of the Typst packages decker-typeset carries, by package. */
function typstPackages() {
  const preview = join(kit, "crates", "decker-typeset", "packages", "preview");
  return readdirSync(preview).flatMap((name) =>
    readdirSync(join(preview, name)).map((version) => ({
      name,
      version,
      licence: "see the files",
      files: licenceFiles(join(preview, name, version)),
    })),
  );
}

/** The license files of the dictionaries, one entry a language folder. */
function dictionaries() {
  const folder = join(kit, "crates", "decker-spell", "dictionaries");
  return readdirSync(folder).map((language) => ({
    name: `dictionaries/${language}`,
    version: "",
    licence: "see the files",
    files: licenceFiles(join(folder, language)).concat(
      readdirSync(join(folder, language))
        .filter((name) => /^README_.*\.txt$/.test(name))
        .map((name) => ({ name, text: readFileSync(join(folder, language, name), "utf8").trim() })),
    ),
  }));
}

/** The license files of the fonts in decker-typeset, one entry a family. */
function fonts() {
  const folder = join(kit, "crates", "decker-typeset", "fonts");
  return readdirSync(folder).map((family) => ({
    name: `fonts/${family}`,
    version: "",
    licence: "SIL Open Font License 1.1",
    files: [{ name: "OFL.txt", text: readFileSync(join(folder, family, "OFL.txt"), "utf8").trim() }],
  }));
}

/** What decker's own Python holds, which decker gets for a person who asks (python.mjs). */
function ownPython() {
  const text = readFileSync(join(kit, "installer", "python-licences.txt"), "utf8").trim();
  return [{ name: "decker's own Python", version: "", licence: "PSF-2.0 and others; decker downloads it from python-build-standalone when the person asks", files: [{ name: "python-licences.txt", text }] }];
}

/** What is copied into the source from elsewhere, under a license that asks to be said. */
function copied() {
  const licence = join(kit, "crates", "decker-convert", "src", "symbol_fonts.LICENSE");
  return [
    {
      name: "dingbat-to-unicode",
      version: "1.0.2",
      licence: "BSD-2-Clause",
      files: [{ name: "LICENSE", text: readFileSync(licence, "utf8").trim() }],
    },
  ];
}

/**
 * One part of the notices: the list of what it holds, then each distinct license text once,
 * after the names of those that carry it. A package without license files is listed with
 * its license expression only.
 */
function part(title, entries) {
  const lines = [`${"=".repeat(78)}`, title, `${"=".repeat(78)}`, ""];
  for (const entry of entries) lines.push(`${entry.name} ${entry.version}`.trim() + `: ${entry.licence}`);
  // Texts that differ only in their spaces and line breaks (the Apache license is copied in
  // many ways) are the same text: the first copy is written.
  const byText = new Map();
  for (const entry of entries) {
    for (const file of entry.files) {
      const key = file.text.replace(/\s+/g, " ");
      const found = byText.get(key) ?? { text: file.text, users: [] };
      found.users.push(`${entry.name} ${entry.version}`.trim() + ` (${file.name})`);
      byText.set(key, found);
    }
  }
  for (const { text, users } of byText.values()) {
    lines.push("", "-".repeat(78), `Carried by: ${users.join(", ")}`, "-".repeat(78), "", text);
  }
  return lines.join("\n");
}

/** The whole text of the notices. */
export function notices() {
  const header = [
    "Third-party notices of decker",
    "",
    "decker is under the MIT licence or the Apache licence 2.0, at your option (LICENSE-MIT,",
    "LICENSE-APACHE). It carries the entries below, each under its own licence, whose texts follow.",
    "The fonts carried by the typst-assets crate are under the licences in its NOTICE file below;",
    "those decker adds for slides are in part 4.",
    "",
  ].join("\n");
  return [
    header,
    part("1. Rust crates linked into the programs", crates()),
    part("2. Typst packages carried by the typesetter", typstPackages()),
    part("3. Spelling dictionaries", dictionaries()),
    part("4. Fonts for slides and for Arabic", fonts()),
    part("5. JavaScript packages compiled into the windows", npmPackages()),
    part("6. Tables copied into the programs", copied()),
    part("7. The Python that decker can get", ownPython()),
    "",
  ].join("\n\n");
}

/** Writes the notices to a file (made with its folder) and gives its path. */
export function writeNotices(file) {
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, notices());
  return file;
}

// Run on its own: writes to the path given, or prints where it wrote in the target folder.
if (process.argv[1] && basename(process.argv[1]) === "third-party-notices.mjs") {
  const file = process.argv[2] ?? join(kit, "target", "installer", "THIRD-PARTY-NOTICES.txt");
  console.log(writeNotices(file));
}
