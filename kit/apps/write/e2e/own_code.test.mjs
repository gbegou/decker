// decker Write from end to end: Typst code of the document that never ends. The document is shown without it, the
// person goes on typing, is asked, and the code is left out once they stop it.

import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { start, until } from "./harness.mjs";
import { TEXT, atEndOfSecondParagraph, savedMatching } from "./steps.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

/** Typst that would run for years. */
const ENDLESS = `
\`\`\`{=typst}
#let f(n, k) = if n == 0 { 1 } else { f(n - 1, 2 * k) + f(n - 1, 2 * k + 1) }
#let all = f(61, 0)
\`\`\`
`;

test("a document with code that never ends opens, is typed in, and the code is left out once stopped", async () => {
  // `open` waits for the pages.
  const { page, file } = await rig.open(TEXT + ENDLESS);
  const question = page.locator("[data-question=takes-long]");
  assert.equal(await question.count(), 0, "the pages come before the question");
  await atEndOfSecondParagraph(page);
  await page.keyboard.type(" Swift");
  await question.waitFor({ timeout: 30000 });
  await question.locator("[data-answer=stop]").click();
  await until(async () => /takes too long/.test(await page.locator("body").innerText()), "the problem is said");
  await page.keyboard.type("ly");
  await savedMatching(page, file, /Swiftly/);
  await page.waitForTimeout(1500);
  assert.equal(await question.count(), 0, "what was stopped is not tried again");
  await page.close();
});

test("the person who keeps waiting is not asked again, and can close the document", async () => {
  const { page } = await rig.open(TEXT + ENDLESS);
  const question = page.locator("[data-question=takes-long]");
  await question.waitFor({ timeout: 30000 });
  await question.locator("[data-answer=wait]").click();
  await question.waitFor({ state: "detached" });
  await page.waitForTimeout(1500);
  assert.equal(await question.count(), 0);
  await page.close();
});
