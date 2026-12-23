// Which lines of the front ends the browser tests run: `npm run e2e:coverage` in kit/apps.
//
// It runs the browser tests of the four apps with the count of Chromium on, brings the
// counts back from the built scripts to the sources with their source maps, and prints, for
// each folder and for the least covered files, the share of the lines that ran at least once.
// A line counts when some code of it is in the built script: comments and types do not.
//
//   npm run e2e:coverage              the four apps
//   npm run e2e:coverage -- write     one of them

import { spawnSync } from "node:child_process";
import { mkdtemp, readdir, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { decodedMappings, TraceMap } from "@jridgewell/trace-mapping";

const apps = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const wanted = process.argv.slice(2).length > 0 ? process.argv.slice(2) : ["write", "stage", "talk", "library"];

/** The lines of each source file, by path: whether each ran. */
const lines = new Map();

/** For each character of a script, whether it ran: the smallest range around it decides. */
function ran(script) {
  const covered = new Uint8Array(script.source.length);
  for (const { ranges } of script.functions) {
    // The ranges of a function go from the widest to the narrowest.
    for (const { startOffset, endOffset, count } of ranges) covered.fill(count > 0 ? 1 : 0, startOffset, endOffset);
  }
  return covered;
}

/** Adds what a page ran of a script to `lines`. `map` says which source each piece is from. */
function add(script, map) {
  const covered = ran(script);
  let start = 0;
  const text = script.source.split("\n");
  decodedMappings(map).forEach((segments, row) => {
    for (const [column, source, line] of segments) {
      if (source === undefined) continue;
      const file = map.sources[source];
      if (!file || file.includes("node_modules") || !file.includes("/src/")) continue;
      const known = lines.get(file) ?? new Map();
      lines.set(file, known);
      known.set(line, known.get(line) || covered[start + column] === 1);
    }
    start += (text[row]?.length ?? 0) + 1;
  });
}

/** Runs the tests of one app and adds what they ran. */
async function measure(app) {
  const folder = await mkdtemp(join(tmpdir(), "decker-coverage-"));
  const env = { ...process.env, DECKER_COVERAGE: folder };
  const npm = process.platform === "win32" ? "npm.cmd" : "npm";
  spawnSync(npm, ["run", "e2e", "--workspace", app], { cwd: apps, env, stdio: "inherit", shell: process.platform === "win32" });
  const maps = new Map();
  for (const name of await readdir(folder)) {
    for (const script of JSON.parse(await readFile(join(folder, name), "utf8"))) {
      // `page.mjs` leaves the map at the end of the script when it counts.
      const inline = script.source?.match(/sourceMappingURL=data:application\/json[^,]*;base64,([A-Za-z0-9+/=]+)/);
      if (!inline) continue;
      if (!maps.has(script.url)) {
        const read = JSON.parse(Buffer.from(inline[1], "base64").toString("utf8"));
        // The sources are said from the folder of the script: `assets`, in the folder `buildPage` makes.
        const from = join(tmpdir(), "page", "assets");
        read.sources = read.sources.map((source) => source && relative(apps, resolve(from, source)).replaceAll("\\", "/"));
        maps.set(script.url, new TraceMap(read));
      }
      add(script, maps.get(script.url));
    }
  }
  await rm(folder, { recursive: true, force: true });
}

for (const app of wanted) await measure(app);

const files = [...lines].map(([file, known]) => ({ file, all: known.size, ran: [...known.values()].filter(Boolean).length }));
const share = ({ all, ran }) => `${((100 * ran) / all).toFixed(1).padStart(5)} %`;
const folders = new Map();
for (const { file, all, ran } of files) {
  const folder = file.split("/").slice(0, file.startsWith("ui/") ? 3 : 2).join("/");
  const sum = folders.get(folder) ?? { all: 0, ran: 0 };
  folders.set(folder, { all: sum.all + all, ran: sum.ran + ran });
}
console.log("\nLines the browser tests run, by folder");
for (const [folder, sum] of [...folders].sort()) console.log(`${share(sum)}  ${String(sum.all).padStart(6)}  ${folder}`);
console.log("\nThe least covered files of 20 lines or more");
const least = files.filter((one) => one.all >= 20).sort((a, b) => a.ran / a.all - b.ran / b.all);
for (const one of least.slice(0, 40)) console.log(`${share(one)}  ${String(one.all).padStart(6)}  ${one.file}`);
const total = files.reduce((sum, one) => ({ all: sum.all + one.all, ran: sum.ran + one.ran }), { all: 0, ran: 0 });
console.log(`\n${share(total)}  of ${total.all} lines`);
