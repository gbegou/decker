// The test of the content security policy (kit/apps/policy.mjs) that each app has: what does not come with the program is
// neither run nor loaded nor sent.
//
// That the policy refuses nothing the apps need is not here: every page of the browser tests has it, and a file fails when one of
// its pages was refused something (`watched` in page.mjs).

import assert from "node:assert/strict";
import { until } from "../smoke/driver.mjs";
import { refusals } from "./page.mjs";

/** What is refused, as the browser names it: the part of the policy, and what it was about. */
const REFUSED = [
  "script-src-elem inline",
  "script-src-attr inline",
  "script-src eval",
  "script-src-elem http://localhost:9/script.js",
  "img-src http://localhost:9/picture.png",
  "connect-src http://localhost:9/words",
];

/** Tries on a page what a hostile document would, if some of it came to be read as HTML. */
export async function refusesWhatIsNotItsOwn(page) {
  refusals(page);
  await page.evaluate(() => {
    window.refusedHere = [];
    document.addEventListener("securitypolicyviolation", (event) => window.refusedHere.push(`${event.effectiveDirective} ${event.blockedURI}`));
    // An address of this computer where nothing listens: nothing leaves it if the policy is lost.
    const elsewhere = "http://localhost:9/";
    const script = document.createElement("script");
    script.textContent = "window.ranInline = true";
    const handler = document.createElement("div");
    handler.innerHTML = `<button onclick="window.ranHandler = true"></button>`;
    const remote = Object.assign(document.createElement("script"), { src: `${elsewhere}script.js` });
    document.body.append(script, handler, remote);
    handler.firstChild.click();
    new Image().src = `${elsewhere}picture.png`;
    void fetch(`${elsewhere}words`, { method: "POST", body: "the text" }).catch(() => {});
    // A moment later: what a test runs itself may use `eval`, whatever the policy says.
    setTimeout(() => {
      try {
        window.ranEval = window.eval("true");
      } catch {
        // As it should be.
      }
    });
  });
  const told = () => page.evaluate(() => window.refusedHere);
  await until(async () => (await told()).length >= REFUSED.length, "the policy to refuse everything", 5000).catch(() => {});
  assert.deepEqual([...new Set(await told())].sort(), [...REFUSED].sort());
  assert.deepEqual(await page.evaluate(() => [window.ranInline, window.ranHandler, window.ranEval]), [undefined, undefined, undefined]);
}
