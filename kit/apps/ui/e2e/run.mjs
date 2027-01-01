// Runs the browser tests of an app: `npm run e2e` in kit/apps/write, stage or talk.
//
// It builds the page once, gives its folder to every test file, and starts Node's test
// runner on them. The temporary folders of the tests (a document each) are all in one, removed
// at the end: thousands stayed on the disk otherwise.
//
// Several files run side by side, one for every two processors: each has its own program, settings,
// ports and browser, and a browser with its program keeps about two processors busy. The tests of one
// file run one after the other.
//
// What follows on the command line goes to Node's test runner:
//
//   npm run e2e -- --test-name-pattern "comma"      the tests with this in their name
//   npm run e2e -- e2e/spelling.test.mjs            one file
//   npm run e2e -- --test-concurrency=1             one file at a time, to look for a test that others disturb

import { spawnSync } from "node:child_process";
import { mkdtemp, readdir, rm } from "node:fs/promises";
import { availableParallelism, tmpdir } from "node:os";
import { join } from "node:path";
import { buildPage } from "./page.mjs";

const app = process.cwd();
const given = process.argv.slice(2);
const named = given.some((argument) => argument.endsWith(".mjs"));
// The list is made here: the shell of Windows does not write `e2e/*.test.mjs` out.
const files = named ? [] : (await readdir(join(app, "e2e"))).filter((name) => name.endsWith(".test.mjs")).map((name) => join("e2e", name));
const beside = given.some((argument) => argument.startsWith("--test-concurrency"))
  ? []
  : [`--test-concurrency=${Math.max(1, Math.floor(availableParallelism() / 2))}`];
const page = await buildPage(app);
const place = await mkdtemp(join(tmpdir(), "decker-e2e-run-"));
let status = 1;
try {
  const env = { ...process.env, DECKER_PAGE: page, TMPDIR: place, TEMP: place, TMP: place };
  const done = spawnSync(process.execPath, ["--test", ...beside, ...given, ...files.sort()], { stdio: "inherit", cwd: app, env });
  status = done.status ?? 1;
} finally {
  await rm(page, { recursive: true, force: true });
  await rm(place, { recursive: true, force: true, maxRetries: 5 });
}
process.exit(status);
