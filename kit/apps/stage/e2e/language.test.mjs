// decker Stage in another language than English.

import { after, before } from "node:test";
import { languageTests } from "../../ui/e2e/language.mjs";
import { start } from "./harness.mjs";

let rig;
before(async () => (rig = await start()));
after(() => rig?.stop());

languageTests({ rig: () => rig, open: async (prepare) => (await rig.open(1, prepare)).page });
