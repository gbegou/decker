// How long an app takes to start and how much memory it holds, on the three systems. CI runs it on
// the installed programs; the numbers are in docs/dev/installer.md.
//
//   node installer/measure.mjs <program of an app> [<another> ...]
//
// Each program is started four times, on settings of its own, and all of them once together. The
// first start is told apart: on a fresh machine it is the slowest. The times are read in the log
// (docs/dev/diagnosing.md), counted from the moment the program is asked for:
//   program   its first line: the system has loaded it
//   window    its window is made, with the web view in it
//   page      the page runs and says so: the person sees the app
// The memory is what the system's own monitor counts for the program and its web view: the private
// working set on Windows, the footprint on a Mac, the proportional set (PSS) on Linux.

import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";

const system = process.platform;
const pause = (milliseconds) => new Promise((done) => setTimeout(done, milliseconds));

/** What a command prints; nothing when it fails, as when a process ended meanwhile. */
function said(program, ...words) {
  return spawnSync(program, words, { encoding: "utf8", maxBuffer: 2 ** 26 }).stdout ?? "";
}

/** The processes that run: `[{ id, parent, name, bytes }]`, `bytes` where the list has it. */
function processes() {
  if (system === "win32") {
    const list = said("powershell", "-NoProfile", "-Command",
      "$b=@{}; Get-CimInstance Win32_PerfRawData_PerfProc_Process | % { $b[[int]$_.IDProcess]=$_.WorkingSetPrivate };" +
      "Get-CimInstance Win32_Process | % { '{0},{1},{2},{3}' -f $_.ProcessId,$_.ParentProcessId,$b[[int]$_.ProcessId],$_.Name }");
    return list.trim().split(/\r?\n/).map((line) => line.split(",")).map(([id, parent, bytes, name]) => ({ id: +id, parent: +parent, name, bytes: +bytes }));
  }
  const list = said("ps", "-axo", "pid=,ppid=,comm=").trim().split("\n");
  return list.map((line) => /^\s*(\d+)\s+(\d+)\s+(.*)$/.exec(line)).filter(Boolean).map(([, id, parent, name]) => ({ id: +id, parent: +parent, name }));
}

/** The memory of one process, in bytes. */
function bytesOf(one) {
  if (system === "win32") return one.bytes || 0;
  if (system === "darwin") {
    const [, size, unit] = /Footprint:\s+([\d.]+)\s*(KB|MB|GB)/.exec(said("sudo", "-n", "footprint", "-p", String(one.id))) ?? [0, 0, "KB"];
    return size * { KB: 2 ** 10, MB: 2 ** 20, GB: 2 ** 30 }[unit];
  }
  const file = `/proc/${one.id}/smaps_rollup`;
  try {
    return 1024 * Number(/^Pss:\s+(\d+)/m.exec(readFileSync(file, "utf8"))?.[1] ?? 0);
  } catch {
    return 0;
  }
}

/** The programs started and what belongs to them. The web view of a Mac is no child of the app: what
 *  WebKit runs now and did not `before` is counted. */
function belonging(started, before) {
  const all = processes();
  const ours = new Set(started);
  for (let more = true; more; ) {
    const found = all.filter((one) => !ours.has(one.id) && ours.has(one.parent));
    found.forEach((one) => ours.add(one.id));
    more = found.length > 0;
  }
  const known = new Set(before.map((one) => one.id));
  const webkit = (one) => system === "darwin" && one.name.includes("com.apple.WebKit") && !known.has(one.id);
  return all.filter((one) => ours.has(one.id) || webkit(one));
}

/** Starts a program; gives what stops it, and the times of its log in milliseconds. */
function start(program) {
  const config = mkdtempSync(join(tmpdir(), "decker-measure-"));
  const env = { ...process.env, DECKER_SETTINGS_FOLDER: config };
  const began = Date.now();
  const child = spawn(program, ["--debug"], { env, stdio: "ignore" });
  child.once("error", (error) => console.error(`${program}: ${error.message}`));
  const log = join(config, "logs", "decker-debug.log");
  const at = (pattern) => {
    const line = existsSync(log) && readFileSync(log, "utf8").split("\n").find((one) => pattern.test(one));
    return line ? Date.parse(line.split(" ")[0]) - began : null;
  };
  const times = () => ({ program: at(/ started: /), window: at(/ window \S+ made/), page: at(/ window::page: /) });
  const stop = () => {
    if (system === "win32") spawnSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], { stdio: "ignore" });
    else child.kill();
  };
  return { id: child.pid, config, times, stop };
}

/** Waits until the page of a program is there, one minute at most. */
async function shown(app) {
  for (let left = 600; left > 0 && app.times().page === null; left -= 1) await pause(100);
  return app.times();
}

/** Starts programs together, waits until they rest, and gives their times and their memory. */
async function round(programs) {
  const before = processes();
  const apps = programs.map(start);
  const times = await Promise.all(apps.map(shown));
  await pause(5000);
  const all = belonging(apps.map((app) => app.id), before);
  const megabytes = Math.round(all.reduce((sum, one) => sum + bytesOf(one), 0) / 2 ** 20);
  apps.forEach((app) => app.stop());
  await pause(2000);
  apps.forEach((app) => rmSync(app.config, { recursive: true, force: true, maxRetries: 5, retryDelay: 500 }));
  return { times, megabytes, processes: all.length };
}

const programs = process.argv.slice(2);
const words = (times) => `program ${times.program}, window ${times.window}, page ${times.page} ms`;
for (const program of programs) {
  const rounds = [];
  for (let turn = 0; turn < 4; turn += 1) rounds.push(await round([program]));
  const [first, ...others] = rounds;
  const middle = others.sort((a, b) => a.times[0].page - b.times[0].page)[1];
  console.log(`MEASURE ${basename(program)}: first start ${words(first.times[0])}; then ${words(middle.times[0])}; ${middle.megabytes} MB in ${middle.processes} processes`);
}
if (programs.length > 1) {
  const together = await round(programs);
  console.log(`MEASURE all ${programs.length} together: ${together.megabytes} MB in ${together.processes} processes`);
}
