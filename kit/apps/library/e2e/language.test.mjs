// A window of decker Library in the language chosen in another program.

import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => (rig = await start()));
after(() => rig?.stop());

test("the title of the window follows the language, when that comes after the library", async () => {
  await writeFile(join(rig.settings, "settings.toml"), 'language = "fr"\n');
  // The settings are read beside the library, and either can come first: here the settings wait.
  const held = [];
  const prepare = (page) =>
    page.routeWebSocket(/.*/, (socket) => {
      const server = socket.connectToServer();
      socket.onMessage((message) => (String(message).includes('"Options"') ? held.push(() => server.send(message)) : server.send(message)));
    });
  const { page } = await rig.open("", { prepare });
  await until(async () => (await page.title()) === "library.bib – Bibliography", "the title in English");
  assert.ok(held.length > 0, "the settings wait");
  for (const send of held.splice(0)) send();
  await until(async () => (await page.title()) === "library.bib – Bibliographie", "the title in French");
  await page.close();
});
