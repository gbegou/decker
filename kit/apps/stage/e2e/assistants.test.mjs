// decker Stage from end to end with an assistant: `decker mcp` runs as an assistant's program
// would start it, finds the window that has the talk open, and works there. The person sees
// it, undoes what it did, answers what it asks, and stops it.

import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { isFitted } from "../../ui/e2e/pictures.mjs";
import { png } from "../../ui/smoke/person.mjs";
import { start, until } from "./harness.mjs";

const decker = process.env.DECKER ?? fileURLToPath(new URL("../../../target/debug/decker", import.meta.url));

/** How long a tool may take, in milliseconds. Without a limit, one never answered hangs the run. */
const PATIENCE = 30_000;

let rig;
let program;
before(async () => {
  rig = await start();
});
after(async () => {
  program?.kill();
  await rig.stop();
});

/** Starts `decker mcp` on a folder; gives a function that calls a tool. */
function assistant(folder) {
  program = spawn(decker, ["mcp", "--root", folder], {
    stdio: ["pipe", "pipe", "inherit"],
    env: { ...process.env, DECKER_SETTINGS_FOLDER: rig.settingsFolder },
  });
  const waiting = new Map();
  createInterface({ input: program.stdout }).on("line", (line) => {
    const message = JSON.parse(line);
    waiting.get(message.id)?.(message.result ?? message.error);
  });
  let next = 0;
  const send = (method, params) =>
    new Promise((resolve, reject) => {
      next += 1;
      const late = setTimeout(() => reject(new Error(`no answer to ${method} ${params.name ?? ""}`)), PATIENCE);
      waiting.set(next, (answer) => {
        clearTimeout(late);
        resolve(answer);
      });
      program.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", id: next, method, params })}\n`);
    });
  const hello = { protocolVersion: "2025-11-25", capabilities: {}, clientInfo: { name: "Helper", version: "1" } };
  const ready = send("initialize", hello).then(() => {
    program.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" })}\n`);
  });
  return async (name, values) => {
    await ready;
    return send("tools/call", { name, arguments: values });
  };
}

test("an assistant works in the window, and the person undoes, answers and stops it", async () => {
  const { page, folder } = await rig.open();
  const slides = page.locator("[data-slide-item]");
  await until(async () => (await slides.count()) === 3, "three slides");
  const call = assistant(folder);
  const talk = folder;

  const added = await call("edit_presentation", { document: talk, label: "Add a closing slide", edits: [{ op: "add_slide" }] });
  assert.ok(!added.isError, JSON.stringify(added));
  await until(async () => (await slides.count()) === 4, "the slide of the assistant");
  const line = page.locator("[data-assistant]");
  await line.getByText("Last action: Add a closing slide").waitFor();
  if (process.env.DECKER_PICTURES) await page.screenshot({ path: join(process.env.DECKER_PICTURES, "assistant.png") });

  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  const undo = page.locator("[data-menu-command=undo]");
  assert.match(await undo.innerText(), /Undo: Helper: Add a closing slide/);
  await undo.click();
  await until(async () => (await slides.count()) === 3, "the slide to be taken back");

  const to = join(folder, "talk.pptx");
  const exporting = call("export", { document: talk, format: "powerpoint", to });
  await line.locator("[data-answer=no]").waitFor();
  if (process.env.DECKER_PICTURES) await page.screenshot({ path: join(process.env.DECKER_PICTURES, "question.png") });
  await line.locator("[data-answer=no]").click();
  assert.ok((await exporting).isError);
  assert.ok(!existsSync(to));
  // The assistant hears the answer before the window does: a click now could still be on the
  // buttons of the first question, and would answer nothing.
  await until(async () => (await line.locator("[data-answer]").count()) === 0, "the first question to go");
  const again = call("export", { document: talk, format: "powerpoint", to });
  await line.locator("[data-answer=once]").click();
  assert.ok(!(await again).isError);
  assert.ok(existsSync(to));

  await line.locator("[data-assistant-stop=true]").click();
  await page.locator("[data-assistant=Stopped]").waitFor();
  assert.ok((await call("outline", { document: talk })).isError);
  await line.locator("[data-assistant-stop=false]").click();
  await page.locator("[data-assistant=Idle]").waitFor();
  assert.ok(!(await call("outline", { document: talk })).isError);

  // When its program ends, its line goes.
  program.stdin.end();
  await until(async () => (await line.count()) === 0, "the line to go");
});

test("what an assistant proposes waits in the panel, and comments go both ways", async () => {
  const { page, folder } = await rig.open();
  const slides = page.locator("[data-slide-item]");
  await until(async () => (await slides.count()) === 3, "three slides");
  const call = assistant(folder);
  const edits = [
    { op: "replace_text", find: "The moon", with: "Our moon" },
    { op: "add_slide", fill: { title: "What next?" } },
  ];
  const proposed = await call("edit_presentation", { document: folder, label: "A warmer end", edits, propose: true });
  assert.ok(!proposed.isError, JSON.stringify(proposed));

  // The panel opens by itself, with a picture of each slide as it would be.
  const waiting = page.locator("[data-proposal]");
  await until(async () => (await waiting.locator("img").count()) === 2, "the two pictures");
  assert.equal(await slides.count(), 3);
  if (process.env.DECKER_PICTURES) await page.screenshot({ path: join(process.env.DECKER_PICTURES, "review.png") });
  // By keyboard: the next change gets it, on the same button.
  await page.locator("[data-proposal=Change] [data-decide=Reject]").focus();
  await page.keyboard.press("Enter");
  await until(async () => (await waiting.count()) === 1, "one proposal to be left");
  await until(() => waiting.locator("[data-decide=Reject]").evaluate((one) => one === document.activeElement), "the keyboard on the next change");
  await waiting.locator("[data-decide=Accept]").click();
  await until(async () => (await slides.count()) === 4, "the slide that was accepted");
  await until(async () => (await waiting.count()) === 0, "nothing to wait");

  const field = page.getByLabel("Comment", { exact: true });
  await field.fill("Too dense");
  await field.press("Enter");
  await page.getByLabel("Comment", { exact: true }).getByText("Too dense").waitFor();
  // Its mark beside the slide reads it, and opens it in the panel when that is closed.
  const mark = page.locator('[data-comment-mark="slide"]');
  assert.match(await mark.getAttribute("aria-label"), /Too dense$/);
  await page.locator("[data-pane=review] [data-close-panel]").click();
  if (process.env.DECKER_PICTURES) await page.screenshot({ path: join(process.env.DECKER_PICTURES, "comment-mark.png") });
  await mark.click();
  await page.locator("[data-comment].opened").getByText("Too dense").waitFor();
  const read = await call("read_review", { document: folder });
  const said = read.content[0].text;
  assert.match(said, /Comment \d+ on slide 1 .*Too dense/);
  const reply_to = Number(said.match(/Comment (\d+)/)[1]);
  await call("comment", { document: folder, reply_to, text: "Cut in two?" });
  await page.getByLabel("Comment", { exact: true }).getByText("Cut in two?").waitFor();
  program.stdin.end();
});

test("a proposal is drawn with pictures for the size of the panel", async () => {
  // The picture of the sample, much larger than the panel.
  const { page, folder } = await rig.open(1, (_, folder) => writeFile(join(folder, "tank.png"), png(3000, 1875)));
  await until(async () => (await page.locator("[data-slide-item]").count()) === 3, "three slides");
  const call = assistant(folder);
  const edits = [{ op: "replace_text", find: "In the tank", with: "In a tank" }];
  const proposed = await call("edit_presentation", { document: folder, label: "Another title", edits, propose: true });
  assert.ok(!proposed.isError, JSON.stringify(proposed));
  const drawn = page.locator("[data-proposal] img");
  await drawn.waitFor();
  // A picture that is replaced while it is read is looked at again.
  await until(() => isFitted(drawn).catch(() => false), "the slide as proposed, made for its size");
  program.stdin.end();
  await page.close();
});

test("a change of the theme is proposed, shown with its fields and a slide, and made when accepted", async () => {
  const { page, folder, file } = await rig.open();
  await until(async () => (await page.locator("[data-slide-item]").count()) === 3, "three slides");
  const call = assistant(folder);
  const edits = [{ op: "change_design", name: "Ocean", set: { style: { accent: "#7a1f2b" } } }];
  const proposed = await call("edit_presentation", { document: folder, label: "A calmer accent", edits, propose: true });
  assert.ok(!proposed.isError, JSON.stringify(proposed));
  const card = page.locator("[data-proposal=Design]");
  await card.locator("img").waitFor();
  assert.match(await card.innerText(), /Change theme “Ocean”/);
  assert.match(await card.locator("[data-proposed-fields]").innerText(), /Accent color/);
  assert.equal(await card.locator(".color").last().getAttribute("aria-label"), "#7a1f2b");
  // The first slide uses the theme and shows no accent: the picture is of one that would look different.
  const drawn = () => card.locator("img").evaluate(async (image) => (await fetch(image.src)).text());
  assert.match(await drawn(), /#7a1f2b/);
  if (process.env.DECKER_PICTURES) await page.screenshot({ path: join(process.env.DECKER_PICTURES, "design-proposal.png") });
  await card.locator("[data-decide=Accept]").click();
  await until(async () => (await card.count()) === 0, "the proposal to be made");
  await page.keyboard.press("Control+s");
  await until(async () => /accent = "#7a1f2b"/.test(await readFile(file, "utf8")), "the accent to be saved");
  program.stdin.end();
  await page.close();
});

test("a change of the title block waits with the fields it changes, and is made when accepted", async () => {
  const { page, folder, file } = await rig.open();
  await until(async () => (await page.locator("[data-slide-item]").count()) === 3, "three slides");
  const call = assistant(folder);
  const edits = [{ op: "change_presentation", set: { title: "Spring tides", date: "May 2027" } }];
  const proposed = await call("edit_presentation", { document: folder, label: "Name the season", edits, propose: true });
  assert.ok(!proposed.isError, JSON.stringify(proposed));
  const card = page.locator("[data-proposal=Head]");
  await card.waitFor();
  assert.match(await card.innerText(), /Change title block/);
  const fields = await card.locator("[data-proposed-fields]").innerText();
  assert.match(fields, /Date:.*May 2027/);
  assert.match(fields, /Title:.*Spring tides/);
  assert.doesNotMatch(await readFile(file, "utf8"), /Spring tides/);
  if (process.env.DECKER_PICTURES) await page.screenshot({ path: join(process.env.DECKER_PICTURES, "head-proposal.png") });
  await card.locator("[data-decide=Accept]").click();
  await until(async () => (await card.count()) === 0, "the proposal to be made");
  await page.keyboard.press("Control+s");
  await until(async () => /^title = "Spring tides"/m.test(await readFile(file, "utf8")), "the title to be saved");
  program.stdin.end();
  await page.close();
});
