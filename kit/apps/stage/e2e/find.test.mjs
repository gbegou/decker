// decker Stage from end to end: words found and replaced in the slides and in the speaker notes,
// and versions of the presentation saved and restored.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { slowly } from "../../ui/e2e/fields.mjs";
import { lateMessages } from "../../ui/e2e/page.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** The rank of the slide shown, from 0. */
const shown = (page) =>
  page.evaluate(() => {
    const id = document.querySelector(".sheet[data-slide]")?.dataset.slide;
    return [...document.querySelectorAll("[data-slide-item]")].findIndex((item) => item.dataset.slideItem === id);
  });

/** Saves with the keyboard, waits for the file to be written and gives it. */
async function saved(page, file) {
  const status = page.locator("[data-status=saved]");
  await until(async () => (await status.innerText()) === "Not saved", "the change to be shown");
  await page.keyboard.press("Control+s");
  await until(async () => (await status.innerText()) === "Saved", "the presentation to be saved");
  return readFile(file, "utf8");
}

test("words are found in the notes and on the slides, and replaced one by one or all at once", async () => {
  const { page, file } = await rig.open(1, undefined, (text) => text.replace("Start with the photograph.", "Show the Tank, not the sea."));
  await page.locator("svg.overlay").first().waitFor();
  await page.keyboard.press("Control+f");
  const bar = page.getByRole("search", { name: "Find and replace" });
  const words = bar.getByRole("textbox", { name: "Find" });
  const count = bar.locator("[data-find=count]");
  await words.fill("tank");
  await until(async () => (await count.innerText()) === "3 results", "the finds");

  // Those of the slide shown are marked before any is gone to: here one, in the notes.
  const inNotes = page.locator("[data-pane=notes] [data-found]");
  await inNotes.waitFor();
  assert.equal(await page.locator("[data-pane=notes] .current").count(), 0, "the person is at none yet");
  // The first is in the notes of the first slide, marked there; the keyboard stays in the bar.
  await page.keyboard.press("Enter");
  await page.locator("[data-pane=notes] .current").waitFor();
  assert.equal(await page.locator("[data-pane=notes] [data-found]").innerText(), "Tank");
  assert.equal(await shown(page), 0);
  // The second is the title of the third slide, which comes and shows it selected.
  await page.keyboard.press("Enter");
  await until(async () => (await count.innerText()) === "2 of 3" && (await shown(page)) === 2, "the slide of the second find");
  await page.locator("rect.letters").first().waitFor({ state: "attached" });
  // Both words of the slide are marked, the one the person is at among them; the notes are not.
  await until(async () => (await page.locator("rect.found").count()) === 2, "every find of the slide");
  assert.equal(await inNotes.count(), 0, "the notes are not marked any more");
  assert.equal(await words.evaluate((field) => field === document.activeElement), true);

  await bar.getByRole("textbox", { name: "Replace with" }).fill("basin");
  await bar.getByRole("button", { name: "Replace", exact: true }).click();
  await until(async () => (await count.innerText()) === "2 of 2", "the find that is left on this slide");
  await bar.getByRole("button", { name: "Replace all" }).click();
  await until(async () => (await count.innerText()) === "No results", "nothing left to find");
  await page.keyboard.press("Escape");
  await until(async () => (await bar.count()) === 0, "the bar to close");
  assert.equal(await page.locator("[data-found]").count(), 0, "the marks go with the bar");
  const text = await saved(page, file);
  assert.match(text, /In the basin/);
  assert.match(text, /Show the basin, not the sea\./);
  await page.close();
});

test("Enter right after the words are typed goes to the first find, however late the finds come", async () => {
  for (const [key, there, slide] of [["Enter", "1 of 3", 0], ["Shift+Enter", "3 of 3", 2]]) {
    const { page } = await rig.open(1, slowly, (text) => text.replace("Start with the photograph.", "Show the Tank, not the sea."));
    await page.locator("svg.overlay").first().waitFor();
    await page.keyboard.press("Control+f");
    await page.keyboard.type("tank");
    await page.keyboard.press(key);
    const count = page.locator("[data-find=count]");
    assert.equal(await count.innerText(), "", "nothing is said before the finds come");
    await until(async () => (await count.innerText()) === there && (await shown(page)) === slide, "the find gone to");
    await page.close();
  }
});

test("the find bar opens before the window has the whole presentation", async () => {
  const { page } = await rig.open(1, (page) => lateMessages(page, '"type":"SlidesModel"', 2500));
  await page.locator("svg.overlay").first().waitFor();
  await page.keyboard.press("Control+f");
  await page.keyboard.type("tank");
  await page.keyboard.press("Enter");
  const count = page.locator("[data-find=count]");
  await until(async () => (await count.innerText()) === "1 of 2", "the first find");
  await page.close();
});

test("a version of a presentation is saved, and restored after changes", async () => {
  const { page, file } = await rig.open();
  await page.locator("svg.overlay").first().waitFor();
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator("[data-menu-command=toggleVersions]").click();
  const versions = page.getByRole("region", { name: "Versions" });
  await versions.getByPlaceholder("Description").fill("As presented");
  await versions.getByRole("button", { name: "Save version" }).click();
  await versions.getByText("As presented").waitFor();
  const before = await readFile(file, "utf8");
  await page.locator("textarea[data-notes]").fill("Say hello.");
  // The version takes the notes even before the pause after which they are sent.
  await versions.getByRole("button", { name: "Save version" }).click();
  await until(async () => (await versions.getByRole("article").count()) === 2, "the second version");
  assert.match(await readFile(file, "utf8"), /Say hello\./);

  await versions.getByRole("article").filter({ hasText: "As presented" }).getByRole("button", { name: "Restore" }).click();
  await until(async () => (await page.locator("textarea[data-notes]").inputValue()) === "Start with the photograph.", "the notes of the version");
  assert.equal(await readFile(file, "utf8"), before);
  await page.close();
});

test("the fields show the version restored, though the window never heard of what was typed", async () => {
  // On a slow machine, the presentation the window asked for after the notes were typed comes once
  // the version is restored. Here it is held back until then.
  const kept = [];
  let hold = false;
  const { page } = await rig.open(1, (page) =>
    page.routeWebSocket(/.*/, (socket) => {
      const server = socket.connectToServer();
      socket.onMessage((message) => {
        if (hold && String(message).includes(`"type":"SlidesModel"`)) kept.push(() => server.send(message));
        else server.send(message);
      });
    }),
  );
  await page.locator("svg.overlay").first().waitFor();
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator("[data-menu-command=toggleVersions]").click();
  const versions = page.getByRole("region", { name: "Versions" });
  await versions.getByRole("button", { name: "Save version" }).click();
  await versions.getByRole("article").waitFor();
  const notes = page.locator("textarea[data-notes]");
  const before = await notes.inputValue();
  const name = page.getByRole("textbox", { name: "Section name", exact: true });
  const named = await name.inputValue();
  hold = true;
  await name.fill("Greetings");
  await notes.fill("Say hello.");
  await versions.getByRole("button", { name: "Restore" }).click();
  await until(async () => (await versions.getByRole("article").count()) === 3, "the version restored");
  await until(() => kept.length > 0, "the window to ask for the presentation");
  hold = false;
  kept.forEach((go) => go());
  await until(async () => (await notes.inputValue()) === before, "the notes of the version");
  await until(async () => (await name.inputValue()) === named, "the section of the version");
  await page.close();
});

test("notes just typed can be saved, though what the window hears then is from before them", async () => {
  // On a slow machine, the news that the presentation is saved comes after the next notes were typed.
  const kept = [];
  let hold = false;
  const { page } = await rig.open(1, (page) =>
    page.routeWebSocket(/.*/, (socket) => {
      const server = socket.connectToServer();
      server.onMessage((message) => {
        if (hold && String(message).includes(`"type":"SlideDelta"`)) kept.push(() => socket.send(message));
        else socket.send(message);
      });
    }),
  );
  await page.locator("svg.overlay").first().waitFor();
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator("[data-menu-command=toggleVersions]").click();
  const versions = page.getByRole("region", { name: "Versions" });
  hold = true;
  await versions.getByRole("button", { name: "Save version" }).click();
  await versions.getByRole("article").waitFor();
  await until(() => kept.length > 0, "the news that it is saved");
  // The button is watched: it would be off only until the notes are sent.
  await versions.getByRole("button", { name: "Save version" }).evaluate((button) => {
    window.wentOff = 0;
    window.notesTyped = () => new MutationObserver(() => (window.wentOff += button.disabled ? 1 : 0)).observe(button, { attributes: true });
  });
  await page.locator("textarea[data-notes]").fill("Say hello.");
  await until(() => versions.getByRole("button", { name: "Save version" }).isEnabled(), "the button to be on");
  await page.evaluate(() => window.notesTyped());
  hold = false;
  kept.forEach((go) => go());
  await page.waitForTimeout(200);
  assert.equal(await page.evaluate(() => window.wentOff), 0);
  await versions.getByRole("button", { name: "Save version" }).click();
  await until(async () => (await versions.getByRole("article").count()) === 2, "the second version");
  await page.close();
});

test("notes just typed are in the file that Ctrl+S writes", async () => {
  const { page, file } = await rig.open();
  await page.locator("svg.overlay").first().waitFor();
  await page.locator("textarea[data-notes]").click();
  await page.keyboard.press("Control+a");
  await page.keyboard.type("Say hello.");
  await page.keyboard.press("Control+s");
  await until(async () => /Say hello\./.test(await readFile(file, "utf8")), "the notes in the file");
  await page.waitForTimeout(700);
  assert.equal(await page.locator("[data-status=saved]").innerText(), "Saved");
  await page.close();
});

test("the slides that changed since a version are shown before and after", async () => {
  const { page } = await rig.open();
  await page.locator("svg.overlay").first().waitFor();
  await page.getByRole("menuitem", { name: "View", exact: true }).click();
  await page.locator("[data-menu-command=toggleVersions]").click();
  const versions = page.getByRole("region", { name: "Versions" });
  await versions.getByRole("button", { name: "Save version" }).click();
  await versions.getByRole("article").waitFor();
  const box = page.locator("[data-slides-compare]");
  const compare = versions.getByRole("article").last().getByRole("button", { name: "Compare" });

  await compare.click();
  await box.getByText("No slide changed").waitFor();
  await page.keyboard.press("Escape");
  await box.waitFor({ state: "detached" });

  // Notes just typed count, even before the pause after which they are sent.
  await page.locator("textarea[data-notes]").fill("Say hello.");
  await compare.click();
  const changes = box.getByRole("listitem");
  await changes.first().waitFor();
  assert.equal(await changes.count(), 1);
  assert.match(await changes.first().innerText(), /^Speaker notes changed/);
  for (const side of ["before", "after"]) {
    const image = changes.first().locator(`[data-side=${side}] img`);
    await until(async () => await image.evaluate((one) => one.complete && one.naturalWidth > 0), `the page ${side}`);
  }
  await page.keyboard.press("Escape");

  // Between two versions.
  await versions.getByRole("button", { name: "Save version" }).click();
  await until(async () => (await versions.getByRole("article").count()) === 2, "the second version");
  await compare.click();
  await box.getByRole("combobox").selectOption({ index: 1 });
  await changes.first().waitFor();
  assert.equal(await changes.count(), 1);
  if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
  await page.close();
});
