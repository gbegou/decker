// What a person does around decker's windows, for the smoke tests on Linux: the system's file boxes filled in,
// files dragged from another window, the clipboard shared with other programs, a program killed, two screens.
//
// Everything goes through the system (xdotool, xclip, a small GTK window), and each step waits for what shows that
// the one before is done: nothing waits for a time.

import { spawn, spawnSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { mkdir, mkdtemp, readdir, readFile } from "node:fs/promises";
import { createInterface } from "node:readline";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { crc32, deflateSync } from "node:zlib";
import * as desktop from "./desktop.mjs";
import { decker, processesOf, until } from "./driver.mjs";

/** Runs a program of the system, and gives what it says; `null` when it fails. */
function said(program, args, options = {}) {
  const done = spawnSync(program, args, { maxBuffer: 1 << 26, encoding: "utf8", ...options });
  if (done.error) throw new Error(`${program} is needed: ${done.error.message}`);
  return done.status === 0 ? done.stdout : null;
}

const xdotool = (...args) => said("xdotool", args, { env: { ...process.env, LC_ALL: "C.UTF-8" } });

// ---- Windows of the system ----

/** The windows on the screen: their numbers, and what each is called. */
export function screenWindows() {
  const found = (xdotool("search", "--onlyvisible", "--name", "") ?? "").split("\n").filter(Boolean);
  // One that went meanwhile has no name.
  return found.map((id) => ({ id, title: xdotool("getwindowname", id)?.trim() ?? "" }));
}

/** Waits for a window whose title holds a text, and gives it. In vain, it says which windows there are. */
export const windowCalled = (text, patience) =>
  until(async () => screenWindows().find((one) => one.title.includes(text)), `a window called ${text}`, patience).catch((error) => {
    const titles = screenWindows().map(({ title }) => title).filter(Boolean);
    throw new Error(`${error.message}; on the screen: ${titles.join(", ") || "none"}`, { cause: error });
  });

/** Where a window is on the screen, and its size. */
export function placeOf({ id }) {
  const lines = (xdotool("getwindowgeometry", "--shell", id) ?? "").split("\n").map((line) => line.split("="));
  const { X, Y, WIDTH, HEIGHT } = Object.fromEntries(lines);
  return { x: Number(X), y: Number(Y), width: Number(WIDTH), height: Number(HEIGHT) };
}

/** Gives a window the keyboard, and puts it over the others. */
export function toFront({ id }) {
  xdotool("windowraise", id);
  xdotool("windowfocus", "--sync", id);
}

/** Presses keys, those held together written as xdotool does: `ctrl+shift+s`. */
const keys = (...pressed) => xdotool("key", "--clearmodifiers", ...pressed);

/** Gives the keyboard to the window driven: no window manager does it here when a program starts or another ends. */
export async function focus(app) {
  if (await app.run("return document.hasFocus()")) return;
  toFront(await windowCalled(await app.run("return document.title")));
  await app.until("return document.hasFocus()", "the window to have the keyboard");
}

/** Presses keys in the window driven, as a person who works in it. */
export async function press(app, ...pressed) {
  await focus(app);
  keys(...pressed);
}

/** Presses keys in whichever window has the keyboard. */
export const pressHere = (...pressed) => keys(...pressed);

/** Types a text in the window driven, where its caret is. */
export async function type(app, text) {
  await focus(app);
  desktop.type(text);
}

// ---- The clipboard, as other programs see it ----

/**
 * Puts something on the clipboard (or another selection) as another program does; `type` is its kind: `image/png`.
 * Done once the clipboard gives it back.
 */
export async function giveClipboard(content, type = null, selection = "clipboard") {
  // xclip stays behind to serve it, and is heard of no more: it may not have the clipboard yet when this returns, and
  // a paste would then get what was there before, or nothing.
  const args = ["-selection", selection, ...(type ? ["-t", type] : [])];
  const done = spawnSync("xclip", args, { input: content, stdio: ["pipe", "ignore", "ignore"] });
  if (done.error) throw new Error("xclip is needed: install the package xclip");
  const given = Buffer.from(content);
  await until(async () => clipboardAs(type ?? "UTF8_STRING", selection).equals(given), `the ${selection} to hold what it was given`);
}

/** What the clipboard holds in one of its kinds, as bytes; empty when there is none. */
export function clipboardAs(type, selection = "clipboard") {
  const done = spawnSync("xclip", ["-selection", selection, "-t", type, "-o"], { maxBuffer: 1 << 28, timeout: 5000 });
  return done.status === 0 ? done.stdout : Buffer.alloc(0);
}

/** The kinds the clipboard holds. */
export const clipboardKinds = () => clipboardAs("TARGETS").toString().split("\n").filter(Boolean);

// ---- The file boxes of the system ----

/** What the field with the keyboard holds: selecting it all shows it to the other programs. */
async function fieldText() {
  await giveClipboard("", null, "primary");
  keys("ctrl+a");
  return until(async () => clipboardAs("UTF8_STRING", "primary").toString() || null, "the text of the field", 1000).catch(() => "");
}

/**
 * Fills in the file box of the system that `ask` brings, as a person does: the path is pasted in its name field, and
 * Enter pressed. Gives the title of the box, the name it proposed (`save` boxes: they start in that field), and what
 * `ask` answered. `path` is `null` to leave with Escape; with `whole`, what the box
 * proposes is taken as it is: the folder it opened on, and the name.
 */
export async function fileBox(ask, path, { proposes = false, whole = false } = {}) {
  const before = new Set(screenWindows().map(({ id }) => id));
  // What asks may answer only once the box is closed.
  const asked = Promise.resolve(ask());
  asked.catch(() => {});
  // By its title too: the system makes windows with no name that go at once, seen here when the computer is slow.
  const box = await until(async () => screenWindows().find(({ id, title }) => !before.has(id) && title), "the file box");
  toFront(box);
  const { title } = box;
  // A name without its ending is what the box selects by itself.
  const proposed = proposes ? await until(fieldText, "the name proposed") : null;
  if (whole) {
    // A name alone is taken in the folder the box shows.
    keys("Return");
    await until(async () => !screenWindows().some(({ id }) => id === box.id), "the file box to close");
    return { title, proposed, answer: await asked };
  }
  if (path === null) {
    keys("Escape");
  } else {
    await until(async () => {
      await giveClipboard(path);
      keys("ctrl+a", "ctrl+v");
      return (await fieldText()) === path;
    }, `${path} in the file box`);
  }
  const gone = async () => !screenWindows().some(({ id }) => id === box.id);
  // The box looks the path up meanwhile, and does not take an Enter that comes too early: pressed again, as one does.
  if (path !== null) await until(async () => (keys("Return"), until(gone, "the box to close", 1500)), "the file box to take the path");
  await until(gone, "the file box to close");
  return { title, proposed, answer: await asked };
}

// ---- Files dropped ----

/**
 * Drags files from a window beside and drops them on an element of the window driven, with the mouse. `at` is a
 * point of the element, in parts of its size.
 */
export async function drop(app, files, selector, at = {}) {
  const source = spawn("python3", [fileURLToPath(new URL("drag_files.py", import.meta.url)), "1460", "10", ...files.map((file) => pathToFileURL(file).href)], {
    stdio: ["ignore", "pipe", "inherit"],
    // Its place is in the dots of the screen, whatever the scale of the app.
    env: { ...process.env, GDK_SCALE: "1" },
  });
  const heard = [];
  createInterface({ input: source.stdout }).on("line", (word) => heard.push(word));
  const says = (word, patience) => until(async () => heard.includes(word), `the window of the files to say “${word}” (it said: ${heard.join(", ")})`, patience);
  try {
    await says("ready");
    xdotool("mousemove", "1500", "40", "mousedown", "1");
    // A drag starts once the mouse went a little way with its button down.
    await until(async () => {
      for (const step of [10, 20, 30]) xdotool("mousemove", String(1500 - step), String(40 + step));
      return heard.includes("begun");
    }, "the drag to start");
    const { x, y } = await app.screenPoint(selector, at);
    await until(async () => {
      // It moves a little each time, as a hand does: the window under it answers a mouse that moves.
      const shake = Date.now() % 5;
      xdotool("mousemove", String(Math.round(x) + shake), String(Math.round(y) + shake));
      return heard.includes("accepted");
    }, "the window to take the files");
    xdotool("mouseup", "1");
    await says("ended");
  } finally {
    xdotool("mouseup", "1");
    source.kill();
  }
}

// ---- Programs ----

/** How many decker Libraries run with the settings of an app. */
export const librariesOf = (app) => processesOf(app).filter((pid) => readFileSync(`/proc/${pid}/cmdline`, "utf8").split("\0")[1] === "library").length;

/** Kills the programs of an app, as a crash or a power cut would: nothing is asked and nothing is said. */
export async function kill(app) {
  for (const pid of processesOf(app)) process.kill(Number(pid), "SIGKILL");
  await until(async () => processesOf(app).length === 0, "the program to be gone");
  // The driver learns it by itself; what it answers does not matter.
  await app.leave();
}

/**
 * Kills the web view of an app, as when it runs out of memory: the program goes on with a window whose page is dead.
 * The driver is of no use from there on.
 */
export async function killPage(app) {
  const mine = new Set(processesOf(app));
  const parentOf = (pid) => readFileSync(`/proc/${pid}/stat`, "utf8").split(") ").at(-1).split(" ")[1];
  const pages = readdirSync("/proc").filter((pid) => {
    if (!/^\d+$/.test(pid)) return false;
    try {
      return /WebKitWebProcess/.test(readFileSync(`/proc/${pid}/cmdline`, "utf8")) && mine.has(parentOf(pid));
    } catch {
      // It ended meanwhile.
      return false;
    }
  });
  if (pages.length === 0) throw new Error("no web process of this app was found");
  for (const pid of pages) process.kill(Number(pid), "SIGKILL");
}

/** A box of the system asked for by nobody here: waits until it is on the screen beside the windows `before`, and gives it. */
export const newWindow = (before, patience) => until(async () => screenWindows().find(({ id }) => !before.some((one) => one.id === id)), "a box of the system", patience);

/** Presses keys in a window of the system. */
export function pressIn(window, ...pressed) {
  toFront(window);
  keys(...pressed);
}

/**
 * Starts decker as a menu entry or a double-click does, without a driver, beside an app whose settings it shares.
 * What it shows is seen from its windows. `end()` stops it.
 */
export function startBeside(app, args, program = decker) {
  const child = spawn(program, args, { stdio: "ignore", env: { ...process.env, DECKER_SETTINGS_FOLDER: app.settingsFolder, XDG_DATA_HOME: join(app.settingsFolder, "data") } });
  let code = null;
  child.once("exit", (given) => (code = given ?? -1));
  return { ended: () => until(async () => (code === null ? null : { code }), `decker ${args.join(" ")} to end`), end: () => child.kill() };
}

/** The recovery copies under a folder, as texts. */
export async function copiesIn(folder) {
  const names = (await readdir(folder, { recursive: true })).filter((name) => name.endsWith(".recovery"));
  return Promise.all(names.map((name) => readFile(join(folder, name), "utf8")));
}

// ---- Two screens ----

/**
 * Makes the virtual screen two, side by side, as a computer with a projector: for a run started with
 * `onAScreen({ width: 3200 })`. Gives whether the system took it.
 */
export function twoScreens() {
  if (/projector/.test(said("xrandr", ["--listmonitors"]) ?? "")) return true;
  const half = (left, name, output) => said("xrandr", ["--setmonitor", name, `1600/400x1000/250+${left}+0`, output]) !== null;
  const output = /^(\S+) connected/m.exec(said("xrandr", ["--query"]) ?? "")?.[1];
  return output !== undefined && half(0, "*laptop", output) && half(1600, "projector", output);
}

// ---- Files to use ----

/** A picture, as the bytes of a PNG file: one color, `width` by `height`. */
export function png(width = 160, height = 90, [red, green, blue] = [0, 120, 160]) {
  const part = (kind, body) => {
    const named = Buffer.concat([Buffer.from(kind), body]);
    const [size, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
    size.writeUInt32BE(body.length);
    sum.writeUInt32BE(crc32(named));
    return Buffer.concat([size, named, sum]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width, 0);
  head.writeUInt32BE(height, 4);
  head.set([8, 2, 0, 0, 0], 8);
  const line = Buffer.concat([Buffer.from([0]), Buffer.from(Array.from({ length: width }, () => [red, green, blue]).flat())]);
  const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  return Buffer.concat([signature, part("IHDR", head), part("IDAT", deflateSync(Buffer.concat(Array(height).fill(line)))), part("IEND", Buffer.alloc(0))]);
}

/** A folder of its own for a test, with a space and accents in its name, as a person's has. */
export async function folderFor(name) {
  const folder = join(await mkdtemp(join(tmpdir(), `decker-${name}-`)), "Thèse été 2026");
  await mkdir(folder);
  return folder;
}

// ---- The runs of a script ----

/**
 * Runs the parts of a smoke test, each named, and says how long each took. On the command line, the names of some run
 * only those, and `--times 5` runs them five times in a row, to see that they are steady:
 *
 *     node e2e/person.smoke.mjs recovery drops --times 5
 */
export async function runParts(parts) {
  const given = process.argv.slice(2);
  const at = given.indexOf("--times");
  const times = at < 0 ? 1 : Number(given[at + 1]);
  const names = at < 0 ? given : given.toSpliced(at, 2);
  const unknown = names.filter((name) => !(name in parts));
  if (unknown.length > 0) throw new Error(`no such part: ${unknown.join(", ")} (there are ${Object.keys(parts).join(", ")})`);
  for (const [name, run] of Object.entries(parts)) {
    if (names.length > 0 && !names.includes(name)) continue;
    for (let time = 1; time <= times; time += 1) {
      const began = Date.now();
      await run().catch((error) => {
        throw new Error(`${name}: ${error.message}`, { cause: error });
      });
      console.log(`ok: ${name}${times > 1 ? `, time ${time} of ${times}` : ""} (${Math.round((Date.now() - began) / 1000)} s)`);
    }
  }
}
