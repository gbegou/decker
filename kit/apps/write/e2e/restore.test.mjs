// decker Write from end to end: a version brought back shows in the fields of the panels, also when
// the window hears of what was typed only after it.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { TEXT, menu } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

test("the panels of the document and of the heading show the version restored, though the window never heard of what was typed", async () => {
  // On a slow machine, what the window asked for after the typing comes once the version is restored.
  // Here it is held back until then.
  const kept = [];
  let hold = false;
  const prepare = (page) =>
    page.routeWebSocket(/.*/, (socket) => {
      const server = socket.connectToServer();
      socket.onMessage((message) => {
        if (hold && /"type":"(Whole|Block)"/.test(String(message))) kept.push(() => server.send(message));
        else server.send(message);
      });
    });
  const { page } = await rig.open(`+++\ntitle = "Tides"\n+++\n\n${TEXT}`, {}, { prepare });
  await menu(page, "View", "toggleDocument");
  const title = page.locator("[data-title-part=Title]");
  await until(async () => (await title.inputValue()) === "Tides", "the title");
  await page.locator("[data-pane=outline]").getByRole("button", { name: "Method" }).click();
  await page.keyboard.press("F4");
  const label = page.locator("[data-pane=inspector]").getByLabel("Label", { exact: true });
  await label.waitFor();
  const before = await label.inputValue();
  await menu(page, "View", "toggleVersions");
  const versions = page.getByRole("region", { name: "Versions" });
  await versions.getByRole("button", { name: "Save version" }).click();
  await versions.getByRole("article").waitFor();

  hold = true;
  await label.fill("sec:way");
  await title.fill("Waves");
  await versions.getByRole("button", { name: "Restore" }).click();
  await until(async () => (await versions.getByRole("article").count()) === 3, "the version restored");
  await until(() => kept.length > 0, "the window to ask");
  hold = false;
  kept.forEach((go) => go());
  await until(async () => (await title.inputValue()) === "Tides", "the title of the version");
  await until(async () => (await label.inputValue()) === before, "the label of the version");
  await page.waitForTimeout(300);
  assert.deepEqual([await title.inputValue(), await label.inputValue()], ["Tides", before], "and they stay");
  await page.close();
});
