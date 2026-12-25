// How long it takes from a key to the letter on the screen, in the browser, on long documents.
//
//   cargo build --release -p decker && cargo build --release -p decker-session --example speed
//   cd apps/write && node e2e/speed.mjs                  thesis and plain, 10 and 100 pages
//   cd apps/write && node e2e/speed.mjs thesis 300       one document (book 300: a thesis of ten long chapters)
//
// The time is taken inside the page: from the key, as the browser receives it, to the first
// frame painted with a new picture on a page. `first` is from the opening of the page of the
// app to the first picture. How to read the table: docs/dev/speed.md.

import { spawnSync } from "node:child_process";
import { mkdtemp, readFile, readdir, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const target = fileURLToPath(new URL("../../../target/release/", import.meta.url));
process.env.DECKER ??= join(target, "decker");
const { start, until } = await import("./harness.mjs");
const { spyOnDrawing, typeAndTime } = await import("./keys.mjs");

/** The text and the other files of a long document. */
async function long(filling, pages) {
  const folder = await mkdtemp(join(tmpdir(), "decker-speed-"));
  const made = spawnSync(join(target, "examples/speed"), ["write", filling, pages, folder], { stdio: "inherit" });
  if (made.status !== 0) throw new Error("the document was not written: build the example `speed`");
  const files = {};
  for (const one of await readdir(folder, { recursive: true, withFileTypes: true })) {
    const path = join(one.parentPath, one.name);
    if (one.isFile()) files[relative(folder, path)] = await readFile(path);
  }
  await rm(folder, { recursive: true });
  const text = files["document.md"].toString();
  delete files["document.md"];
  return { text, files };
}

const median = (values) => values.toSorted((a, b) => a - b)[Math.floor(values.length / 2)];
const cell = (value) => value.toFixed(0).padStart(8);

const given = process.argv.slice(2);
const wanted = given.length === 2 ? [given] : ["plain", "thesis"].flatMap((name) => ["10", "100"].map((pages) => [name, pages]));
const app = await start();
console.log("document    pages    first   place       median   worst");
try {
  for (const [filling, pages] of wanted) {
    const { text, files } = await long(filling, pages);
    const opened = Date.now();
    const { page } = await app.open(text, files, { prepare: spyOnDrawing });
    const first = Date.now() - opened;
    // The whole is there when the status bar counts the pages; the start is typed in before.
    let head = `${filling.padEnd(11)}${pages.padStart(6)}${cell(first)}   `;
    // A thesis starts with its title and lists, and ends with an index: there is no text to type in.
    const [start, end] = filling.startsWith("book") ? [0.1, 0.8] : [0, 1];
    for (const [name, where] of [["start", start], ["middle", 0.5], ["end", end]]) {
      await page.evaluate((where) => {
        const area = document.querySelector(".area");
        area.scrollTop = where * (area.scrollHeight - area.clientHeight);
      }, where);
      await until(() => page.evaluate(() => document.querySelectorAll(".sheet img").length > 0), "a page");
      await page.waitForTimeout(1500);
      await page.mouse.click(600, 420);
      await page.waitForTimeout(1000);
      // No space: one at the end of a line changes nothing that is seen, and would be waited for.
      const took = await typeAndTime(page, "thedepthsofthewavetank");
      console.log(`${head}${name.padEnd(9)}${cell(median(took))}${cell(Math.max(...took))}`);
      head = " ".repeat(28);
    }
    await page.close();
  }
} finally {
  await app.stop();
}
