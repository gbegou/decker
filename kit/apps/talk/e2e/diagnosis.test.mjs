// decker Talk: what a person can do when something goes wrong (ui/e2e/diagnosis.mjs). It has no
// menus: the commands are on the page of keys (F1). Nothing is typed in Talk, so the secret word is
// in the notes of the presentation.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { diagnosisTests, SECRET } from "../../ui/e2e/diagnosis.mjs";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Puts the secret word in the speaker's notes. */
const secret = async (_folder, toml) => toml.replace("Start with the photograph.", SECRET);

diagnosisTests({
  rig: () => rig,
  until,
  async open(prepare) {
    const { page } = await rig.open(1, secret, prepare);
    await until(async () => (await page.locator("[data-speaker-notes]").innerText()).includes(SECRET), "the secret to be there");
    return page;
  },
  idleKey: "F9",
  openHelp: (page) => page.keyboard.press("F1"),
  async fail(page) {
    // The session is closed behind Talk's back: the program refuses to show anything more of it.
    const client = await rig.client();
    for (let session = 1; session < 30; session += 1) await client.call({ type: "Close", value: { session } });
    client.close();
    await page.keyboard.press("ArrowRight");
    return "TalkShow";
  },
});

test("the audience never sees the marks of the debug mode", async () => {
  const { page } = await rig.open();
  await page.keyboard.press("F1");
  await page.locator("[data-diagnosis=row]").getByRole("button", { name: "Debug mode" }).click();
  await page.locator("[data-status=debug]").waitFor();
  await page.keyboard.press("Escape");
  const [audience] = await Promise.all([page.waitForEvent("popup"), page.locator("[data-command=openAudience]").click()]);
  await audience.waitForSelector("[data-screen=audience] img");
  await audience.keyboard.press("F8");
  assert.equal(await audience.locator("[data-status=debug], [data-debug-panel], [data-diagnosis]").count(), 0);
  await page.close();
});
