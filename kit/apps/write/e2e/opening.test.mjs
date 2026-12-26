// decker Write from end to end: what is typed while the first pages are still being typeset stays
// where it was typed.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

test("the first pages do not take the caret from what was typed before they came", async () => {
  // A document of many charts takes seconds: here the first pages, and what is selected, are held.
  const kept = [];
  let hold = true;
  let page;
  const prepare = (opened) => {
    page = opened;
    return page.routeWebSocket(/.*/, (socket) => {
      const server = socket.connectToServer();
      server.onMessage((message) => {
        if (hold && /"type":"(Delta|Echo|Pages|Shown)"/.test(String(message))) kept.push(() => socket.send(message));
        else socket.send(message);
      });
    });
  };
  const opened = rig.open("One.\n\nTwo.\n", {}, { prepare });
  await until(() => kept.length > 0, "the first pages");
  const first = kept.length;
  await page.keyboard.type("First");
  await page.keyboard.press("Enter");
  await page.keyboard.type("then ");
  await until(() => kept.length > first, "the session to have what was typed");
  // The window shows the pages of the start before it hears of what was typed.
  kept.slice(0, first).forEach((go) => go());
  const { file } = await opened;
  await page.waitForTimeout(300);
  hold = false;
  kept.slice(first).forEach((go) => go());
  await page.keyboard.type("more ");
  await page.keyboard.press("Control+s");
  const saved = await until(async () => {
    const text = await readFile(file, "utf8");
    return text.includes("First") && text;
  }, "the file to be saved");
  assert.match(saved, /First\n\n+then more One\./);
  await page.close();
});
