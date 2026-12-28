// decker Write from end to end: its page runs nothing that does not come with the program, asks nothing of the network, and
// cannot be made to by what a document holds.

import { after, before, test } from "node:test";
import { refusesWhatIsNotItsOwn } from "../../ui/e2e/policy.mjs";
import { start } from "./harness.mjs";

let rig;
before(async () => {
  rig = await start();
});
after(() => rig.stop());

test("a script, a picture or a request that is not the program's own is refused", async () => {
  const { page } = await rig.open("Deep water.\n");
  await refusesWhatIsNotItsOwn(page);
  await page.close();
});
