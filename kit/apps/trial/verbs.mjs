// The verbs of a trial: what a person does at a screen, and nothing else. None takes a selector, none
// reads the document or calls the program: a tester who is stuck is a finding, not a fault of the trial.

import { readFile, stat } from "node:fs/promises";
import { extname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { isPresent, still, unlessBox, whatShows } from "./eyes.mjs";
import { APPS, nameOf } from "./desktop.mjs";
import { at, dropAt, findIn, lineOf, linesOf, pickAt } from "./seen.mjs";

/** A sentence for the tester: the verb could not be done. */
class Refusal extends Error {}
const refuse = (sentence) => {
  throw new Refusal(sentence);
};

/** The options that are followed by a value, and those that are not. */
const WITH_VALUE = ["in", "nth", "near", "for", "folder", "person"];
const ALONE = ["double", "right", "shift", "ctrl", "new"];
/** The verbs whose words are taken as they are. */
const TEXTS = ["type", "note", "fault"];
/** The kinds of the files that are dropped, by their endings. */
const TYPES = { ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".svg": "image/svg+xml", ".pdf": "application/pdf", ".gif": "image/gif", ".webp": "image/webp" };
/** The names of the keys, as the browser writes them. */
const NAMED = ["Backspace", "Tab", "Enter", "Escape", "Delete", "Insert", "Home", "End", "PageUp", "PageDown", "ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Shift", "Control", "Alt", "Meta", "Space", ...Array.from({ length: 12 }, (_, at) => `F${at + 1}`)];
/** The keys by the names people give them, in small letters. */
const KEYS = {
  ...Object.fromEntries(NAMED.map((name) => [name.toLowerCase(), name])),
  ...{ ctrl: "Control", cmd: "Meta", esc: "Escape", del: "Delete", return: "Enter", left: "ArrowLeft", right: "ArrowRight", up: "ArrowUp", down: "ArrowDown", pgup: "PageUp", pgdn: "PageDown" },
};

/** Parts what the tester typed: the words, and the options. */
export function parse(words) {
  const [verb, ...rest] = words;
  const options = {};
  const plain = [];
  while (rest.length > 0) {
    const word = rest.shift();
    const name = word.startsWith("--") ? word.slice(2) : null;
    // What is typed may begin with "--" too: only what stands before it is an option.
    const isText = TEXTS.includes(verb) && (plain.length > 0 || name !== "in");
    if (!isText && WITH_VALUE.includes(name)) options[name] = rest.shift() ?? refuse(`${word} needs a value.`);
    else if (!isText && ALONE.includes(name)) options[name] = true;
    else if (!isText && name !== null) refuse(`There is no option ${word}. See \`help\`.`);
    else plain.push(word);
  }
  return { verb, words: plain, options };
}

/** The key as the browser names it: "Ctrl+s" is "Control+s". */
export function keyOf(text) {
  // "Ctrl++" is Ctrl and the key "+".
  const parts = text.length > 1 && text.endsWith("+") ? [...text.slice(0, -1).split("+").filter(Boolean), "+"] : text.split("+");
  const names = parts.map((one) => KEYS[one.toLowerCase()] ?? one);
  // With Shift the letter is a capital, without it is not, however it was written.
  const last = names.at(-1);
  if (names.length > 1 && last.length === 1) names[names.length - 1] = names.includes("Shift") ? last.toUpperCase() : last.toLowerCase();
  return names.join("+");
}

/** The words as numbers, or a sentence about what the verb wants. */
function numbers(words, count, usage) {
  const all = words.map(Number);
  if (all.length !== count || all.some((one) => !Number.isFinite(one))) refuse(`Usage: ${usage}`);
  return all;
}

/** What a question of the system says, and how to answer it. */
function boxLine(box) {
  if (box.kind === "prompt") {
    const proposed = box.proposed ? ` It proposes the name “${box.proposed}”.` : "";
    return `A box of the system asks for a file: “${box.says.replace(/^Path: /, "")}”.${proposed}\nAnswer with: choose PATH${box.proposed ? " (or choose, for that name in your folder)" : ""}, or cancel. For a file to be made: choose --new PATH.`;
  }
  if (box.kind === "chooser") return "A box of the system asks for a file to open. Answer with: choose PATH, or cancel.";
  if (box.kind === "beforeunload") return "A box asks: “Close the window? Changes you made may not be saved.” Answer with: answer yes, or answer no.";
  return `A box asks: “${box.says}” Answer with: answer yes, or answer no.`;
}

/** Starts the verbs of the trial in `folder`, which act on `desk` and are kept in `log`. */
export function startVerbs(folder, desk, log) {
  /** The windows the tester was told of. */
  const known = new Set();
  const pathOf = (name) => join(folder, "pictures", name);

  /** The place of some words in a window; refuses when they are nowhere, or in several places. */
  const placeOf = async (window, words, { nth, near } = {}) => {
    const seen = await whatShows(window);
    const found = findIn(seen, words);
    if (found.length === 0) refuse(`Nothing in this window shows “${words}”. Look at the picture, or use read.`);
    if (near) {
      const [by] = [findIn(seen, near)[0] ?? refuse(`Nothing in this window shows “${near}”.`)];
      found.sort((a, b) => Math.hypot(a.x - by.x, a.y - by.y) - Math.hypot(b.x - by.x, b.y - by.y));
      return found[0];
    }
    if (nth) return found[Number(nth) - 1] ?? refuse(`There are only ${found.length}.`);
    if (found.length > 1) refuse(`“${words}” shows in ${found.length} places. Add --nth N, --near WORDS, or click a place:\n${found.map((one, index) => `${index + 1}. ${lineOf(one)}`).join("\n")}`);
    return found[0];
  };

  /** Moves the pointer, as a hand does: the window sees it on the way. */
  const move = async (window, x, y) => {
    const { width, height } = window.page.viewportSize();
    if (x < 0 || y < 0 || x >= width || y >= height) refuse(`The window is ${width} × ${height}: ${x},${y} is outside.`);
    await window.page.mouse.move(x, y, { steps: 4 });
    window.pointer = [x, y];
  };

  const holding = async (window, options, act) => {
    const keys = [options.shift && "Shift", options.ctrl && "Control"].filter(Boolean);
    for (const key of keys) await window.page.keyboard.down(key);
    await act();
    for (const key of keys) await window.page.keyboard.up(key);
  };

  const clickAt = async (window, x, y, options, what) => {
    await move(window, x, y);
    const there = await window.page.evaluate(at, [x, y]);
    if (there?.list) {
      window.list = { x, y, options: there.list };
      return `A list opened. Choose with: pick OPTION\n${there.list.map((one) => `  ${one.isOn ? "•" : " "} ${one.text}${one.isOff ? " (grey)" : ""}`).join("\n")}`;
    }
    if (there?.isColor) {
      window.list = { x, y, color: true };
      return `The system's box of colors opened, on ${there.color}. Choose with: pick '#rrggbb'`;
    }
    const button = options.right ? "right" : "left";
    await holding(window, options, () => window.page.mouse.click(x, y, { button, clickCount: options.double ? 2 : 1 }));
    return `Clicked ${what}.`;
  };

  /** Clicks words, and says so when what they are on is grey. */
  const clickOn = async (window, words, options) => {
    const one = await placeOf(window, words, options);
    if (one.isOff) refuse(`“${one.name}” is grey: it cannot be used now.`);
    return clickAt(window, one.x, one.y, options, `“${one.name}” at ${one.x},${one.y}`);
  };

  /** The file somebody chose, as the box of the system would let them. */
  const fileFor = async (person, words, options, box) => {
    let path = words.length > 0 ? resolve(person.files, words.join(" ")) : box.proposed ? join(person.files, nameOf(box.proposed)) : refuse("Which file? choose PATH");
    let found = await stat(path).catch(() => null);
    if (found?.isDirectory() && box.proposed && !options.new) {
      path = join(path, nameOf(box.proposed));
      found = await stat(path).catch(() => null);
    }
    if (!found && !options.new && !box.proposed) refuse(`There is no ${path}. For a file or a folder to be made: choose --new PATH`);
    if (!(await stat(join(path, "..")).catch(() => null))) refuse(`There is no folder ${join(path, "..")}.`);
    return { path, isOver: Boolean(found?.isFile() && (box.proposed || options.new)) };
  };

  /** What a person does in a window. Each gives a sentence, and where the hand was for the record. */
  const HANDS = {
    async click(window, words, options, marks) {
      if (words.length === 2 && words.every((one) => /^\d+(\.\d+)?$/.test(one))) {
        const [x, y] = words.map(Number);
        marks.push([x, y]);
        return clickAt(window, x, y, options, `at ${x},${y}`);
      }
      if (words.length === 0) refuse("Usage: click X Y, or click WORDS");
      const said = await clickOn(window, words.join(" "), options);
      marks.push(window.pointer);
      return said;
    },
    async menu(window, words, _options, marks) {
      if (words.length !== 2) refuse('Usage: menu TITLE ITEM, for example menu Insert "Table"');
      const [title, item] = words;
      const named = (all, name) => findIn({ texts: [], controls: all }, name);
      const bar = named((await whatShows(window)).controls.filter((one) => one.isInBar), title)[0] ?? refuse(`There is no menu “${title}”. See menus.`);
      const isOpen = (await whatShows(window)).controls.some((one) => one.isInMenu);
      if (isOpen) await window.page.keyboard.press("Escape");
      await clickAt(window, bar.x, bar.y, {}, "");
      await still(window, 2000);
      const items = (await whatShows(window)).controls.filter((one) => one.isInMenu);
      const found = named(items, item);
      if (found.length === 0) refuse(`The menu “${title}” is open, and shows no “${item}”:\n${items.map((one) => `  ${one.name}${one.isOff ? " (grey)" : ""}`).join("\n")}`);
      if (found[0].isOff) refuse(`“${found[0].name}” is grey: it cannot be used now.`);
      marks.push([found[0].x, found[0].y]);
      await clickAt(window, found[0].x, found[0].y, {}, "");
      return `Chose “${found[0].name}” in the menu “${bar.name}”.`;
    },
    async pick(window, words) {
      const list = window.list ?? refuse("No list is open: click one first.");
      const wanted = words.join(" ");
      let value = wanted;
      if (list.color) {
        if (!/^#[0-9a-f]{6}$/i.test(wanted)) refuse("A color is written '#rrggbb', for example '#c04000'.");
      } else {
        const same = list.options.filter((one) => one.text.toLowerCase() === wanted.toLowerCase());
        const [option] = same.length > 0 ? same : list.options.filter((one) => one.text.toLowerCase().includes(wanted.toLowerCase()));
        if (!option) refuse(`The list has no “${wanted}”: ${list.options.map((one) => one.text).join(", ")}`);
        if (option.isOff) refuse(`“${option.text}” is grey.`);
        value = option.text;
      }
      window.list = null;
      await window.page.evaluate(pickAt, [list.x, list.y, value]);
      return `Chose “${value}”.`;
    },
    async type(window, words) {
      if (words.length === 0) refuse("Usage: type TEXT");
      await window.page.keyboard.type(words.join(" "), { delay: 12 });
      return "Typed it.";
    },
    async press(window, words) {
      if (words.length === 0) refuse("Usage: press KEY [KEY…]");
      for (const word of words) {
        // The system's list takes Escape: the page under it never hears of it.
        const hadList = window.list !== null && window.list !== undefined;
        window.list = null;
        if (hadList && keyOf(word) === "Escape") continue;
        await window.page.keyboard.press(keyOf(word)).catch((error) => (/Unknown key/.test(error.message) ? refuse(`There is no key “${word}”.`) : Promise.reject(error)));
      }
      return `Pressed ${words.join(", ")}.`;
    },
    async drag(window, words, options, marks) {
      const [x, y, toX, toY] = numbers(words, 4, "drag X Y X Y");
      marks.push([x, y], [toX, toY]);
      await move(window, x, y);
      await holding(window, options, async () => {
        await window.page.mouse.down();
        await window.page.mouse.move(toX, toY, { steps: 12 });
        await window.page.mouse.up();
      });
      window.pointer = [toX, toY];
      return `Dragged from ${x},${y} to ${toX},${toY}.`;
    },
    async move(window, words, _options, marks) {
      const [x, y] = numbers(words, 2, "move X Y");
      marks.push([x, y]);
      await move(window, x, y);
      // A tooltip takes its time.
      await window.page.waitForTimeout(900);
      return `The pointer is at ${x},${y}.`;
    },
    async scroll(window, words, _options, marks) {
      const [x, y, down] = numbers(words, 3, "scroll X Y DOWN");
      marks.push([x, y]);
      await move(window, x, y);
      await window.page.mouse.wheel(0, down);
      return `Turned the wheel by ${down}.`;
    },
    async drop(window, words, _options, marks) {
      const [x, y] = numbers(words.slice(-2), 2, "drop FILE… X Y");
      if (words.length < 3) refuse("Usage: drop FILE… X Y");
      marks.push([x, y]);
      const files = [];
      for (const word of words.slice(0, -2)) {
        const path = resolve(window.person.files, word);
        const data = await readFile(path, "base64").catch(() => refuse(`There is no file ${path}.`));
        files.push({ name: nameOf(path), type: TYPES[extname(path).toLowerCase()] ?? "", data, address: pathToFileURL(path).href });
      }
      await window.page.evaluate(dropAt, [x, y, files]);
      return `Let go of ${files.map((one) => one.name).join(", ")} at ${x},${y}.`;
    },
    async resize(window, words) {
      const [width, height] = numbers(words, 2, "resize WIDTH HEIGHT");
      if (width < 320 || height < 240 || width > 4000 || height > 3000) refuse("A window is 320 × 240 to 4000 × 3000.");
      await window.page.setViewportSize({ width, height });
      return `The window is ${width} × ${height}.`;
    },
    async close(window) {
      const gone = new Promise((done) => window.page.once("close", done));
      await window.page.close({ runBeforeUnload: true });
      await Promise.race([gone, new Promise((done) => setTimeout(done, 5000))]);
      return window.page.isClosed() ? `Closed ${window.name}.` : "The window is still open.";
    },
  };

  /** The answers to a question of the system. */
  const ANSWERS = {
    async choose(person, words, options, box) {
      if (box.kind !== "prompt" && box.kind !== "chooser") refuse(boxLine(box));
      const { path, isOver } = await fileFor(person, words, options, box);
      person.box = null;
      await (box.dialog ? box.dialog.accept(path) : box.chooser.setFiles(path));
      return `Chose ${path}.${isOver ? " It was there already: a real box would ask before it is replaced." : ""}`;
    },
    async cancel(person, _words, _options, box) {
      person.box = null;
      await box.dialog?.dismiss();
      return "Closed the box without an answer.";
    },
    async answer(person, words, _options, box) {
      if (box.kind === "prompt" || box.kind === "chooser") refuse(boxLine(box));
      if (words[0] !== "yes" && words[0] !== "no") refuse("Usage: answer yes, or answer no");
      person.box = null;
      const closed = words[0] === "yes" && box.kind === "beforeunload" ? new Promise((done) => box.window.page.once("close", done)) : null;
      await (words[0] === "yes" ? box.dialog.accept() : box.dialog.dismiss());
      await closed;
      return `Answered ${words[0]}.`;
    },
  };

  /** What only looks. */
  const EYES = {
    async see() {
      return "";
    },
    async read(window, words) {
      const part = words.length > 0 ? partOf(words, "read") : null;
      return linesOf(await whatShows(window, part)).join("\n") || "No words of the interface show there. The page and the slides are pictures: use see.";
    },
    async under(window, words, _options, marks) {
      if (words.length > 0) await HANDS.move(window, words, {}, marks);
      const [x, y] = window.pointer;
      const seen = await whatShows(window);
      const isIn = (one) => x >= one.left && x <= one.right && y >= one.top && y <= one.bottom;
      const lines = [...seen.controls.filter(isIn), ...seen.texts.filter(isIn)].map(lineOf);
      const there = await window.page.evaluate(at, [x, y]);
      const tips = seen.texts.filter((one) => one.isTip).map((one) => one.text);
      if (tips.length > 0) lines.push(`Its tooltip: ${tips.join(" ")}`);
      if (lines.length === 0) lines.push(there?.picture ? "A picture (the page, a slide, a drawing)." : "Nothing in particular.");
      return `${lines.join("\n")}\nThe pointer looks like: ${there?.cursor ?? "nothing"}`;
    },
    async menus(window) {
      const { controls } = await whatShows(window);
      const titles = controls.filter((one) => one.isInBar);
      const items = controls.filter((one) => one.isInMenu);
      if (titles.length + items.length === 0) return "This window shows no menu.";
      const lines = items.map((one) => `  ${one.isOn ? "✓ " : ""}${one.name}${one.keys ? `   ${one.keys}` : ""}${one.isOff ? "   (grey)" : ""}`);
      return [`Menus: ${titles.map((one) => one.name).join(", ")}`, ...(items.length > 0 ? ["The open menu:", ...lines] : ["No menu is open: click a title."])].join("\n");
    },
    async wait(window, words, options) {
      const wanted = words.join(" ");
      const patience = 1000 * Number(options.for ?? 60);
      const end = Date.now() + patience;
      const isReady = async () => (wanted ? isPresent(window, wanted) : (await still(window, Math.min(5000, patience))) && !(await isPresent(window, "Typesetting…")));
      while (!(await isReady())) {
        if (Date.now() > end) refuse(wanted ? `“${wanted}” did not show in ${patience / 1000} seconds.` : `The window still changes after ${patience / 1000} seconds.`);
        await window.page.waitForTimeout(150);
      }
      return wanted ? `“${wanted}” shows.` : "The window is still.";
    },
  };

  const partOf = (words, verb) => {
    const [x, y, width, height] = numbers(words, 4, `${verb} [X Y WIDTH HEIGHT]`);
    return { x, y, width, height };
  };
  const frontOf = () => desk.front ?? refuse("No window is open. Start with: open write --folder FOLDER");

  /** Verbs that belong to no window. */
  const DESK = {
    async open(words, options) {
      const [app, ...file] = words;
      if (!APPS.includes(app)) refuse(`Usage: open APP [FILE], where APP is ${APPS.join(", ")}`);
      const name = options.person ?? desk.front?.person.name ?? [...desk.people.keys()][0] ?? "me";
      if (!/^[A-Za-z0-9-]+$/.test(name)) refuse("The name of a person has letters and digits only.");
      let person = desk.people.get(name);
      if (!person && !options.folder) refuse(`Where are the files of ${name}? Add --folder FOLDER.`);
      if (person && options.folder && resolve(options.folder) !== person.files) refuse(`The files of ${name} are in ${person.files}.`);
      const path = file.length > 0 ? resolve(person?.files ?? options.folder, file.join(" ")) : null;
      if (path && !(await stat(path).catch(() => null))) refuse(`There is no ${path}.`);
      person ??= await desk.start(name, resolve(options.folder));
      if (person.isGone) refuse(person.isGone);
      const window = await desk.open(person, app, path);
      return `Opened ${window.name}${desk.people.size > 1 ? ` of ${name}` : ""}.`;
    },
    async windows() {
      const all = [...desk.windows.values()];
      if (all.length === 0) return "No window is open.";
      const lines = [];
      for (const one of all) lines.push(`${one === desk.front ? "*" : " "} ${one.name}  “${await titleOf(one)}”  ${one.person.name}, ${one.person.files}`);
      return lines.join("\n");
    },
    async window(words) {
      desk.front = desk.windows.get(words[0]) ?? refuse(`There is no window ${words[0] ?? ""}. See windows.`);
      return `${desk.front.name} is in front.`;
    },
    async note(words) {
      return words.length > 0 ? "Noted." : refuse("Usage: note TEXT");
    },
    async fault(words) {
      return words.length > 0 ? "Noted as a fault." : refuse("Usage: fault TEXT");
    },
    async stop() {
      return `The trial has ended. Its record: ${join(folder, "index.html")}`;
    },
  };

  /** The title of a window; a window that waits for a question cannot say it. */
  const titleOf = async (window) => (window.title = window.person.box ? (window.title ?? "") : await window.page.title().catch(() => window.title ?? ""));

  /** A picture of a window as it is now, kept; nothing when a question waits or the window is gone. */
  const pictureOf = async (window, part = null) => {
    if (!window || window.person.box || window.page.isClosed()) return null;
    const png = await unlessBox(window.person, window.page.screenshot({ caret: "initial", ...(part ? { clip: part } : {}) })).catch(() => null);
    return png && log.picture(png, window.name);
  };

  /** Does what a verb says in the window in front; gives the sentence, or nothing when a question came up meanwhile. */
  const inWindow = async (verb, words, options, marks) => {
    const window = frontOf();
    const { person } = window;
    if (person.isGone) refuse(`${person.isGone} Its windows can only be closed.`);
    if (ANSWERS[verb]) return ANSWERS[verb](person, words, options, person.box ?? refuse("No box of the system is open."));
    if (person.box) refuse(boxLine(person.box));
    if (verb !== "pick" && verb !== "press" && !EYES[verb]) window.list = null;
    return unlessBox(person, (HANDS[verb] ?? EYES[verb])(window, words, options, marks));
  };

  /** The words that came since the verb began, as a person notices them. */
  const news = (before, after) => {
    const old = new Set(linesOf(before).map((line) => line.replace(/^\s*\d+,\d+\s*/, "")));
    const fresh = linesOf(after).filter((line) => !old.has(line.replace(/^\s*\d+,\d+\s*/, "")));
    if (fresh.length === 0) return "";
    return `New in the window:\n${fresh.slice(0, 14).join("\n")}${fresh.length > 14 ? `\n…and ${fresh.length - 14} more (read)` : ""}`;
  };

  /** Does one verb, keeps it in the record, and gives the answer. */
  const run = async (all) => {
    const step = { did: all.map((one) => (/^[\w.,+#/-]+$/.test(one) ? one : `“${one}”`)).join(" "), kind: "", done: true, marks: [] };
    const said = [];
    let parsed = { verb: all[0], words: [], options: {} };
    try {
      parsed = parse(all);
      const { verb, words, options } = parsed;
      if (options.in) await DESK.window([options.in]);
      const isHand = Boolean(HANDS[verb] ?? ANSWERS[verb]);
      if (!isHand && !EYES[verb] && !DESK[verb]) refuse(`There is no verb “${verb}”. See \`help\`.`);
      step.kind = verb === "note" || verb === "fault" ? verb : "";
      const from = desk.front;
      // Behind a question nothing can be read: what showed before it came is what the answer changes.
      if (isHand && from && !from.person.box) from.shown = await unlessBox(from.person, whatShows(from));
      const shown = isHand ? from?.shown : null;
      if (isHand) step.before = await pictureOf(from);
      said.push(DESK[verb] ? await DESK[verb](words, options) : await inWindow(verb, words, options, step.marks));
      await after(verb, words, { shown, from, said, step });
    } catch (error) {
      step.done = false;
      if (!(error instanceof Refusal)) console.error(error);
      said.push(error instanceof Refusal ? error.message : `The trial itself failed: ${error.message.split("\n")[0]}`);
      if (step.marks.length === 0 && desk.front) step.after = step.after ?? (await pictureOf(desk.front));
    }
    const window = desk.front;
    if (window?.person.isGone && parsed.verb !== "stop") said.push(window.person.isGone);
    Object.assign(step, { person: window?.person.name, window: window?.name, said: said.filter(Boolean).join("\n") });
    step.unseen = [...desk.people.values()].flatMap((one) => one.unseen.splice(0));
    await log.step(step);
    if (step.after) said.push(`Picture of ${window?.name ?? "the window"}: ${pathOf(step.after)}`);
    return { text: said.filter(Boolean).join("\n"), done: step.done, isEnd: parsed.verb === "stop" };
  };

  /** Lets the windows settle after a verb, and tells what came of it. */
  const after = async (verb, words, { shown, from, said, step }) => {
    // What a remark is about is what shows now.
    if (verb === "note" || verb === "fault") return void (step.after = await pictureOf(desk.front));
    if (verb === "windows" || verb === "stop") return;
    const person = desk.front?.person ?? from?.person;
    if (!EYES[verb] && desk.front) {
      const isStill = await unlessBox(person, still(desk.front, 4000));
      // A window opened by the click has a name a moment later.
      await desk.opened(person);
      if (isStill === false) said.push("The window still changes: use wait.");
    }
    for (const [name, one] of desk.windows) {
      // One that came too late for the verb that opened it is told now.
      if (!known.has(name) && verb !== "open") said.push(`A new window is in front: ${name}, “${await titleOf(one)}”.`);
      known.add(name);
    }
    if (from && !desk.windows.has(from.name) && verb !== "close") said.push(`The window ${from.name} has closed.`);
    if (person?.box) return void said.push(boxLine(person.box));
    const window = desk.front;
    if (!window) return;
    for (const address of await desk.addressesOf(window)) said.push(`The app opened ${address} outside decker (in the web browser, or in the program for such files).`);
    if (shown && window === from) said.push(news(shown, await whatShows(window)));
    step.after = await pictureOf(window, verb === "see" && words.length > 0 ? partOf(words, "see") : null);
  };

  return { run };
}
