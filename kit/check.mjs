// Checks the Kit the way CI does, on Linux, macOS and Windows alike. Run it before every
// commit, from anywhere:
//
//   node kit/check.mjs          (or kit/check.sh, which runs this)
//
// It stops at the first step that fails, so its last line is "All green" only when
// everything passed. Plain Node (22 or newer), no package to install and no Unix shell, so
// that the same checks run in an Anaconda Prompt on Windows and in CI there.
//
// It needs Rust and Node (see docs/dev/building.md). The tests that drive decker Write,
// decker Stage and decker Talk in a browser are apart, because they need one: `npm run e2e`
// in kit/apps.

import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

/** The `kit/` folder: this file is in it. */
const kit = dirname(fileURLToPath(import.meta.url));
/** The front ends (an npm workspace). */
const apps = join(kit, "apps");
/** Whether this is Windows, where `npm` is a script (`npm.cmd`) that needs a shell to start. */
const windows = process.platform === "win32";

/**
 * What rustdoc needs to link the examples of the documentation on Windows with the GNU
 * toolchain. Cargo gives the `rustflags` of .cargo/config.toml to rustc only, never to
 * rustdoc: without them an example linked against conda's runtime instead of the one Rust
 * ships, and failed with "undefined reference to `swprintf_s'" (from libgit2). Empty on
 * every other system.
 */
function doctestFlags() {
  const rustc = spawnSync("rustc", ["-vV"], { encoding: "utf8" });
  const gnu = windows && /host: .*windows-gnu/.test(rustc.stdout ?? "");
  return gnu ? { RUSTDOCFLAGS: "-C link-self-contained=yes -C dlltool=x86_64-w64-mingw32-dlltool.exe" } : {};
}

/** Says which step runs, numbered like the summary at the top of each step. */
function step(number, text) {
  console.log(`\n${number}/6 ${text}`);
}

/**
 * Runs a program in a folder and stops the whole check when it fails. The arguments are
 * a list, so nothing needs quoting. `npm` goes through the shell on Windows only: Node
 * refuses to start a `.cmd` file directly there.
 */
function run(folder, command, args, env = {}) {
  const shell = windows && command === "npm";
  const done = spawnSync(command, args, { cwd: folder, stdio: "inherit", shell, env: { ...process.env, ...env } });
  if (done.error) stop(`cannot start \`${command}\`: ${done.error.message}`);
  if (done.status !== 0) stop(`\`${command} ${args.join(" ")}\` failed (exit code ${done.status})`);
}

/** Ends the check with a failing exit code. */
function stop(message) {
  console.error(`\ncheck: ${message}`);
  process.exit(1);
}

/**
 * The Python that has pytest: `PYTHON` when set, else `python3`, else `python` (on Windows
 * `python3` may be the stub that offers the Microsoft Store and runs nothing). `null` when
 * none has pytest.
 */
function pythonWithPytest() {
  const candidates = process.env.PYTHON ? [process.env.PYTHON] : ["python3", "python"];
  return candidates.find((python) => spawnSync(python, ["-m", "pytest", "--version"], { stdio: "ignore" }).status === 0) ?? null;
}

step(1, "Documentation pages (links, keys of the manual); front end: types (svelte-check), unit tests (vitest), build");
run(kit, process.execPath, ["check-docs.mjs"]);
// `npm ci` installs exactly what package-lock.json says; skipped when already done.
if (!existsSync(join(apps, "node_modules"))) run(apps, "npm", ["ci"], { PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD: "1" });
// The manual's page of commands and keys is made from the code: this says when it is stale.
run(apps, "npm", ["run", "--silent", "manual:keys", "--", "--check"]);
// The words of the interface follow docs/dev/wording.md, as far as a program can tell.
run(apps, "npm", ["run", "--silent", "words:check"]);
run(apps, "npm", ["run", "--silent", "check"]);
run(apps, "npm", ["run", "--silent", "test"]);
// The built pages go into the program, which does not compile without them.
for (const app of ["write", "stage", "talk", "library"]) run(apps, "npm", ["run", "--silent", "build", "--workspace", app]);

step(2, "Formatting (cargo fmt)");
run(kit, "cargo", ["fmt", "--all", "--check"]);

step(3, "Lints (cargo clippy): documentation, function length, no unwrap outside tests");
run(kit, "cargo", ["clippy", "--workspace", "--all-targets", "--quiet", "--", "-D", "warnings"]);

step(4, "Tests (cargo test): unit tests, corpus, examples in the documentation");
// First the command line without the windows, as a server or a container has it: it must build with
// no part of Tauri. (Then the tests of the whole build the usual program again, at the same place.)
const parts = spawnSync("cargo", ["tree", "-p", "decker", "--no-default-features", "-e", "normal,build", "--prefix", "none"], { cwd: kit, encoding: "utf8" });
if (parts.status !== 0) stop(`\`cargo tree\` failed: ${parts.stderr}`);
if (/^(tauri|wry|webkit2gtk|gtk) /m.test(parts.stdout)) stop("decker without its feature `apps` still needs Tauri or the web view");
run(kit, "cargo", ["test", "-p", "decker", "--no-default-features", "--quiet"]);
// `--no-fail-fast`: every crate's tests run even after one fails, so that one run (in CI,
// where a run takes long) shows every failure.
run(kit, "cargo", ["test", "--workspace", "--quiet", "--no-fail-fast"], doctestFlags());

step(5, "Documentation (cargo doc): every link in a doc comment resolves");
run(kit, "cargo", ["doc", "--workspace", "--no-deps", "--document-private-items", "--quiet"], { RUSTDOCFLAGS: "-D warnings" });

step(6, "Python package (decker-kit): its tests drive the real program built above");
// pytest must be there already: the check installs nothing. Without it this step is skipped,
// and says so; the generated Python types are then not compared with the Rust messages.
const python = pythonWithPytest();
if (python) run(join(kit, "python"), python, ["-m", "pytest", "-q"]);
else console.log("   skipped: no Python with pytest (pip install pytest to run it, or set PYTHON)");

console.log("\nAll green");
