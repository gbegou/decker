// Runs the browser tests of an app: `npm run e2e` in kit/apps/write, stage or talk.
//
// It builds the page once, gives its folder to every test file, and starts Node's test
// runner on them. What follows on the command line goes to the runner:
// The temporary folders of the tests (a document each) are all in one, removed at the end:
// thousands stayed on the disk otherwise.
//
//   npm run e2e -- --test-name-pattern "comma"      the tests with this in their name
//   npm run e2e -- e2e/spelling.test.mjs            one file

import { spawnSync } from "node:child_process";
import { mkdtemp, readdir, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { buildPage } from "./page.mjs";

const app = process.cwd();
const given = process.argv.slice(2);
const named = given.some((argument) => argument.endsWith(".mjs"));
// The list is made here: the shell of Windows does not write `e2e/*.test.mjs` out.
const files = named ? [] : (await readdir(join(app, "e2e"))).filter((name) => name.endsWith(".test.mjs")).map((name) => join("e2e", name));
const page = await buildPage(app);
const place = await mkdtemp(join(tmpdir(), "decker-e2e-run-"));
let status = 1;
try {
  const env = { ...process.env, DECKER_PAGE: page, TMPDIR: place, TEMP: place, TMP: place };
  const done = spawnSync(process.execPath, ["--test", ...given, ...files.sort()], { stdio: "inherit", cwd: app, env });
  status = done.status ?? 1;
} finally {
  await rm(page, { recursive: true, force: true });
  await rm(place, { recursive: true, force: true, maxRetries: 5 });
}
process.exit(status);
