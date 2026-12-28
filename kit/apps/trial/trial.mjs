#!/usr/bin/env node
// Lets somebody who has only a shell use the real windows of decker: a tester who has read the
// manual and not the source. How it works, and what it leaves out, is in docs/dev/trials.md.
//
//   node trial/trial.mjs start <folder of the trial>     (in kit/apps, after `cargo build -p decker`)
//
// This writes `<folder>/do`, a command with every verb: `<folder>/do help` lists them. The windows
// stay open between two calls: they belong to `server.mjs`, which this program starts and talks to.
//
//   DECKER              the `decker` program (default: kit/target/debug/decker)
//   DECKER_CHROMIUM     the Chromium to use (default: the one Playwright installed)
//   DECKER_TRIAL_PAGES  a folder that keeps the built pages from one trial to the next

import { spawn } from "node:child_process";
import { chmod, mkdir, open, readFile, stat, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { HELP } from "./help.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));

/** Ends with a sentence for the person at the shell. */
function stop(sentence) {
  console.error(sentence);
  process.exit(1);
}

/** Where the server of a trial listens; `null` when none does. */
async function serverOf(folder) {
  try {
    return JSON.parse(await readFile(join(folder, "trial.json"), "utf8"));
  } catch {
    return null;
  }
}

/** A text as one word of a Unix shell. */
const quoted = (text) => `'${text.replaceAll("'", "'\\''")}'`;

/** Starts the server of a trial, and writes the command that speaks to it. */
async function start(folder) {
  if (await serverOf(folder)) stop(`A trial already runs in ${folder}. Use ${join(folder, "do")}, or end it with \`do stop\`.`);
  if (await stat(join(folder, "log.js")).catch(() => null)) stop(`${folder} holds a trial that has ended. Choose another folder.`);
  await mkdir(join(folder, "pictures"), { recursive: true });
  const said = await open(join(folder, "server.log"), "a");
  const server = spawn(process.execPath, [join(here, "server.mjs"), folder], { detached: true, stdio: ["ignore", said.fd, said.fd] });
  let ended = false;
  server.once("exit", () => (ended = true));
  server.unref();
  while (!(await serverOf(folder))) {
    if (ended) stop(`The trial could not start:\n${await readFile(join(folder, "server.log"), "utf8")}`);
    await new Promise((next) => setTimeout(next, 100));
  }
  const command = join(folder, "do");
  await writeFile(command, `#!/bin/sh\nexec ${quoted(process.execPath)} ${quoted(join(here, "trial.mjs"))} in ${quoted(folder)} "$@"\n`);
  await chmod(command, 0o755);
  console.log(`The trial is ready. Its command is:\n  ${command}\nStart with:\n  ${command} help\n  ${command} open write --folder <your folder>`);
  // Without this the program would stay for the server it started.
  process.exit(0);
}

/** Sends a verb and its arguments to the server of a trial, and prints the answer. */
async function send(folder, words) {
  const server = await serverOf(folder);
  if (!server) stop("This trial has ended.");
  let answer;
  try {
    const sent = { method: "POST", headers: { "x-trial": server.token }, body: JSON.stringify({ words, from: process.cwd() }) };
    answer = await (await fetch(`http://127.0.0.1:${server.port}/`, sent)).json();
  } catch (error) {
    stop(`The trial does not answer (${error.cause?.code ?? error.message}). See ${join(folder, "server.log")}.`);
  }
  console.log(answer.text);
  process.exitCode = answer.done ? 0 : 1;
}

const [verb, folder, ...words] = process.argv.slice(2);
if (verb === "start" && folder) await start(resolve(folder));
else if (verb === "in" && folder && words[0] === "help") console.log(HELP);
else if (verb === "in" && folder && words.length > 0) await send(folder, words);
else stop("usage: node trial.mjs start <folder of the trial>\n       <folder of the trial>/do help");
