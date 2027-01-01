// Opens a document and a presentation as a double-click does, on Linux: the system finds the program by the file
// types and the menu entries of the package, and starts it. Run by verify-linux.sh, on the unpacked package:
//
//   node installer/open_by_association.mjs <root of the package>
//
// Nothing is installed: the system is told to look in that folder too, and the settings are in one of their own.
// It needs a screen (it makes a virtual one), `gio`, `update-mime-database` and `update-desktop-database`.

import { spawnSync } from "node:child_process";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { onAScreen } from "../apps/ui/smoke/driver.mjs";
import { kill, windowCalled } from "../apps/ui/smoke/person.mjs";

const root = resolve(process.argv[2]);
const share = join(root, "usr", "share");

/** Runs a program of the system, which must do it. */
function run(program, args, env = process.env) {
  const done = spawnSync(program, args, { encoding: "utf8", env });
  if (done.status !== 0) throw new Error(`${program} ${args.join(" ")}: ${done.stderr || done.error}`);
  return done.stdout;
}

/** What `path` opens with, and the title its window must have. */
async function opens(path, title, env) {
  // What it starts keeps its output: it is not waited for.
  const done = spawnSync("gio", ["open", path], { stdio: ["ignore", "ignore", "inherit"], env });
  if (done.status !== 0) throw new Error(`gio open ${path}: ${done.error ?? done.status}`);
  try {
    await windowCalled(title, 60000);
  } finally {
    await kill({ settingsFolder: env.DECKER_SETTINGS_FOLDER, leave: async () => {} });
  }
  console.log(`   ok: a double-click opens “${title}”`);
}

if (!onAScreen()) {
  // What the package manager does once the files are there.
  run("update-mime-database", [join(share, "mime")]);
  run("update-desktop-database", [join(share, "applications")]);
  const folder = mkdtempSync(join(tmpdir(), "decker-association-"));
  const env = {
    ...process.env,
    PATH: `${join(root, "usr", "bin")}:${process.env.PATH}`,
    XDG_DATA_DIRS: `${share}:/usr/local/share:/usr/share`,
    XDG_DATA_HOME: join(folder, "data"),
    XDG_CONFIG_HOME: join(folder, "config"),
    DECKER_SETTINGS_FOLDER: join(folder, "settings"),
  };
  const samples = new URL("../crates/decker-typeset/tests/samples/", import.meta.url).pathname;
  const [text, slides] = [join(folder, "Mon essai.dkw"), join(folder, "Mon exposé.dks")];
  run(join(root, "usr", "bin", "decker"), ["pack", join(samples, "science"), "--output", text], env);
  run(join(root, "usr", "bin", "decker"), ["pack", join(samples, "talk"), "--output", slides], env);
  await opens(text, "Mon essai — decker Write", env);
  await opens(slides, "Mon exposé — decker Stage", env);
}
