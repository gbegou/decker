// The server of a trial: it holds the windows while the tester thinks, and does one verb at a time.
// `trial.mjs` starts it, and sends it what the tester typed.

import { randomBytes } from "node:crypto";
import { rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { join } from "node:path";
import { startDesk } from "./desktop.mjs";
import { startLog } from "./log.mjs";
import { startVerbs } from "./verbs.mjs";

/** How long the windows wait for a tester who does nothing more, in milliseconds: three hours. */
const PATIENCE = 3 * 3600 * 1000;

const folder = process.argv[2];
const token = randomBytes(16).toString("hex");
const desk = startDesk(folder);
const verbs = startVerbs(folder, desk, await startLog(folder));

/** Ends the trial: the windows, the programs, the server. */
async function stop() {
  server.close();
  await rm(join(folder, "trial.json"), { force: true });
  await desk.stop().catch((error) => console.error(error));
  process.exit(0);
}

let patience = setTimeout(stop, PATIENCE);
/** The verb that is being done: the next one waits for it, as two hands on one mouse would. */
let last = Promise.resolve();

const server = createServer((request, response) => {
  // Only who can read the folder of the trial may act in it, not a page of a browser.
  if (request.headers["x-trial"] !== token) return void response.writeHead(403).end();
  let body = "";
  request.setEncoding("utf8");
  request.on("data", (part) => (body += part));
  request.on("end", () => {
    clearTimeout(patience);
    last = last.then(async () => {
      const { words } = JSON.parse(body);
      const answer = await verbs.run(words);
      response.setHeader("content-type", "application/json");
      response.end(JSON.stringify(answer), () => answer.isEnd && void stop());
      patience = setTimeout(stop, PATIENCE);
    });
  });
});
// This computer only.
server.listen(0, "127.0.0.1", () => void writeFile(join(folder, "trial.json"), JSON.stringify({ port: server.address().port, token }), { mode: 0o600 }));
process.on("SIGTERM", stop);
