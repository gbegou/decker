// What shows in a window, and where: the words, the controls with their names, what is under a point.
//
// Everything here answers for the eye and not for the document: what is scrolled away, hidden, or
// behind a box is left out, for a tester must not know what a person could not see.

/**
 * Runs in the page. Gives the words that show, each with the box it fills, and the controls.
 * `within` (`{x, y, width, height}`) keeps what is in that part of the window.
 */
export function look(within) {
  const window_ = { left: 0, top: 0, right: innerWidth, bottom: innerHeight };
  const part = within ? { left: within.x, top: within.y, right: within.x + within.width, bottom: within.y + within.height } : window_;
  const style = (element) => getComputedStyle(element);
  const meet = (a, b) => ({ left: Math.max(a.left, b.left), top: Math.max(a.top, b.top), right: Math.min(a.right, b.right), bottom: Math.min(a.bottom, b.bottom) });
  const isBox = (box) => box.right - box.left > 1.5 && box.bottom - box.top > 1.5;
  const clean = (text) => text.replace(/\s+/g, " ").trim();
  const clear = (color) => /^(transparent|rgba\(.*, 0\))$/.test(color);

  /** The part of the window an element may fill: what its ancestors cut off is not in it. */
  const rooms = new Map();
  const roomOf = (element) => {
    if (!element) return window_;
    if (rooms.has(element)) return rooms.get(element);
    let room = roomOf(element.parentElement);
    const own = style(element);
    if (own.position === "fixed") room = window_;
    if (room && (own.visibility !== "visible" || Number(own.opacity) < 0.1)) room = null;
    else if (room && !/^visible/.test(own.overflow) && own.display !== "inline") room = meet(room, element.getBoundingClientRect());
    rooms.set(element, room);
    return room;
  };
  /** Whether nothing lies over the middle of a box of an element. */
  const isOnTop = (element, box) => {
    const hit = document.elementFromPoint((box.left + box.right) / 2, (box.top + box.bottom) / 2);
    if (!hit || hit === element || element.contains(hit) || hit.contains(element)) return Boolean(hit);
    // What lets the pointer through is never hit: what is hit is under it, unless it is a box over the window.
    return style(element).pointerEvents === "none" && !hit.closest("[role=dialog], [role=alertdialog], [role=menu]");
  };
  const shownBox = (element, box) => {
    const room = roomOf(element);
    if (!room) return null;
    const shown = meet(room, box);
    return isBox(shown) && isBox(meet(shown, part)) && isOnTop(element, shown) ? shown : null;
  };
  const place = (box) => ({ x: Math.round((box.left + box.right) / 2), y: Math.round((box.top + box.bottom) / 2), left: box.left, top: box.top, right: box.right, bottom: box.bottom });

  /** The letters of a piece of text that show, with "…" where some are cut off. */
  const lettersOf = (node, element) => {
    const range = document.createRange();
    range.selectNodeContents(node);
    const room = roomOf(element);
    const whole = range.getBoundingClientRect();
    if (!room || !isBox(meet(room, whole))) return null;
    if (whole.left >= room.left - 1 && whole.right <= room.right + 1 && whole.top >= room.top - 1 && whole.bottom <= room.bottom + 1) return { text: node.data, box: whole };
    let [text, box, cut] = ["", null, false];
    for (let at = 0; at < node.data.length; at += 1) {
      range.setStart(node, at);
      range.setEnd(node, at + 1);
      const one = range.getBoundingClientRect();
      const [x, y] = [(one.left + one.right) / 2, (one.top + one.bottom) / 2];
      if (x < room.left || x > room.right || y < room.top || y > room.bottom) {
        cut = true;
        continue;
      }
      if (cut && text) text += "…";
      cut = false;
      text += node.data[at];
      box = box ? { left: Math.min(box.left, one.left), top: Math.min(box.top, one.top), right: Math.max(box.right, one.right), bottom: Math.max(box.bottom, one.bottom) } : one;
    }
    return box && { text: cut ? `${text}…` : text, box };
  };

  /** What shows of the text of a field, which may be longer than the field. */
  const valueOf = (field) => {
    if (field.type === "password") return "•".repeat(field.value.length);
    if (field.tagName === "SELECT") return clean(field.selectedOptions[0]?.textContent ?? "");
    const text = field.value || field.placeholder || "";
    if (field.scrollWidth <= field.clientWidth + 1 && field.scrollHeight <= field.clientHeight + 1) return text;
    const [from, to] = field.tagName === "TEXTAREA" ? [field.scrollTop / field.scrollHeight, (field.scrollTop + field.clientHeight) / field.scrollHeight] : [field.scrollLeft / field.scrollWidth, (field.scrollLeft + field.clientWidth) / field.scrollWidth];
    return `${from > 0.01 ? "…" : ""}${text.slice(Math.floor(from * text.length), Math.ceil(to * text.length))}${to < 0.99 ? "…" : ""}`;
  };
  const isField = (element) => element.matches("input:not([type=checkbox], [type=radio], [type=button], [type=file]), textarea, select");
  /** The words of a control, without the keys that do the same. */
  const wordsOf = (element) => {
    const copy = element.cloneNode(true);
    copy.querySelectorAll("kbd, script, style").forEach((one) => one.remove());
    return copy.textContent;
  };
  const nameOf = (element) => {
    const by = element.getAttribute("aria-labelledby");
    const labelled = by && by.split(/\s+/).map((id) => document.getElementById(id)?.textContent ?? "").join(" ");
    // The first words of a label are the name: a hint may follow under the field.
    const label = [...(element.labels ?? [])].map((one) => [...one.childNodes].filter((child) => !child.contains(element) && clean(child.textContent)).map((child) => child.textContent)[0] ?? "").join(" ");
    return clean(element.ariaLabel || labelled || label || (isField(element) ? element.placeholder || "" : wordsOf(element)) || element.getAttribute("data-tip") || "");
  };
  const kindOf = (element) => {
    const role = element.getAttribute("role");
    if (role) return { menuitem: "menu", menuitemcheckbox: "menu", menuitemradio: "menu", option: "option", tab: "tab", checkbox: "box", switch: "box", radio: "choice" }[role] ?? "button";
    if (element.matches("select")) return "list";
    if (element.matches("[type=checkbox]")) return "box";
    if (element.matches("[type=radio]")) return "choice";
    if (element.matches("[type=color]")) return "color";
    if (isField(element)) return "field";
    return element.matches("a") ? "link" : "button";
  };

  const wanted = "button, a[href], input:not([type=hidden], [type=file]), select, textarea, summary, [role=button], [role=menuitem], [role=menuitemcheckbox], [role=menuitemradio], [role=tab], [role=option], [role=checkbox], [role=switch], [role=radio]";
  const controls = [];
  for (const element of document.querySelectorAll(wanted)) {
    const box = shownBox(element, element.getBoundingClientRect());
    if (!box) continue;
    const kind = kindOf(element);
    const isOn = element.checked ?? { true: true, false: false }[element.getAttribute("aria-checked") ?? element.getAttribute("aria-pressed") ?? element.getAttribute("aria-selected")];
    controls.push({
      kind,
      name: nameOf(element),
      // An icon has a name, but no words that show.
      hasWords: isField(element) || kind === "box" || kind === "choice" || clean(element.innerText ?? "") !== "",
      value: isField(element) && kind !== "color" ? valueOf(element) : null,
      isEmpty: isField(element) && kind === "field" && element.value === "",
      isOn: typeof isOn === "boolean" ? isOn : null,
      isOff: element.matches(":disabled, [aria-disabled=true]"),
      keys: clean([...element.querySelectorAll("kbd")].map((one) => one.textContent).join(" ")),
      isInMenu: Boolean(element.closest("[role=menu]")),
      isInBar: Boolean(element.closest("[role=menubar]")) && !element.closest("[role=menu]"),
      ...place(box),
    });
  }

  // The words, gathered by the block they are in: "of" and "5" of "Page 2 of 5" are one line for the eye.
  const lines = new Map();
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const element = node.parentElement;
    if (!clean(node.data) || element.closest("script, style, select, textarea, noscript")) continue;
    if (clear(style(element).color)) continue;
    const seen = lettersOf(node, element);
    if (!seen || !shownBox(element, seen.box)) continue;
    let block = element;
    while (block.parentElement && /^inline$|^contents$/.test(style(block).display)) block = block.parentElement;
    const line = lines.get(block) ?? { isTip: Boolean(block.closest("[role=tooltip]")), text: "", left: Infinity, top: Infinity, right: 0, bottom: 0 };
    line.text += line.right > 0 && seen.box.left - line.right > 2 ? ` ${seen.text}` : seen.text;
    lines.set(block, { ...line, left: Math.min(line.left, seen.box.left), top: Math.min(line.top, seen.box.top), right: Math.max(line.right, seen.box.right), bottom: Math.max(line.bottom, seen.box.bottom) });
  }
  const texts = [...lines.values()].map((line) => ({ text: clean(line.text), isTip: line.isTip, ...place(line) })).filter((line) => line.text);
  return { texts, controls };
}

/** Runs in the page: what is at a point, for the hand. A list and a box of colors are drawn by the system. */
export function at([x, y]) {
  const hit = document.elementFromPoint(x, y);
  if (!hit) return null;
  const field = hit.closest("select, input[type=color]") ?? hit.closest("label")?.querySelector("select, input[type=color]");
  const list = field && !field.disabled ? field : null;
  const picture = hit.closest("img, svg, canvas, video");
  return {
    cursor: getComputedStyle(hit).cursor,
    picture: Boolean(picture) && !hit.closest("button"),
    list: list?.tagName === "SELECT" ? [...list.options].filter((one) => !one.hidden).map((one) => ({ text: one.textContent.trim(), isOff: one.disabled, isOn: one.selected })) : null,
    isColor: list?.type === "color",
    color: list?.type === "color" ? list.value : null,
  };
}

/** Runs in the page: chooses in the list or the box of colors at a point, as the system's own box would. */
export function pickAt([x, y, value]) {
  const hit = document.elementFromPoint(x, y);
  const field = hit.closest("select, input[type=color]") ?? hit.closest("label").querySelector("select, input[type=color]");
  field.focus();
  if (field.tagName === "SELECT") field.selectedIndex = [...field.options].findIndex((one) => one.textContent.trim() === value);
  else field.value = value;
  field.dispatchEvent(new Event("input", { bubbles: true }));
  field.dispatchEvent(new Event("change", { bubbles: true }));
}

/** Runs in the page: files come over the window, held, and are let go. */
export function dropAt([x, y, files]) {
  const held = new DataTransfer();
  for (const { name, type, data } of files) held.items.add(new File([Uint8Array.from(atob(data), (letter) => letter.charCodeAt(0))], name, { type }));
  // File managers write the address of each file beside it.
  held.setData("text/uri-list", files.map((one) => one.address).join("\r\n"));
  const over = document.elementFromPoint(x, y);
  const tell = (kind) => over.dispatchEvent(new DragEvent(kind, { bubbles: true, cancelable: true, composed: true, clientX: x, clientY: y, dataTransfer: held }));
  tell("dragenter");
  tell("dragover");
  tell("drop");
}

/** A name or a text as it is compared: without case, and without the dots of "Open…". */
const plain = (text) => text.toLowerCase().replace(/[“”]/g, '"').replace(/’/g, "'").replace(/(…|\.\.\.)$/, "").trim();

/**
 * What shows some words, among what `look` gave: the controls that have this name, else the
 * texts; those whose whole text it is, else those that begin with it, else those that hold it.
 */
export function findIn(seen, words) {
  const wanted = plain(words);
  const all = [
    ...seen.controls.map((one) => ({ ...one, says: [one.name, one.value ?? ""] })),
    ...seen.texts.map((one) => ({ ...one, kind: "text", name: one.text, says: [one.text] })),
  ];
  for (const matches of [(text) => text === wanted, (text) => text.startsWith(wanted), (text) => text.includes(wanted)]) {
    const found = all.filter((one) => one.says.some((text) => text && matches(plain(text))));
    const kept = found.filter((one) => one.kind !== "text" || !found.some((other) => other.kind !== "text" && isSaidBy(one, other)));
    if (kept.length > 0) return kept;
  }
  return [];
}

/** Whether a text is said with a control: the words on it, or the label beside it. */
function isSaidBy(text, one) {
  const isOn = text.left >= one.left - 2 && text.right <= one.right + 2 && text.top >= one.top - 4 && text.bottom <= one.bottom + 4;
  return isOn || (one.name === (text.text ?? text.name) && Math.hypot(one.x - text.x, one.y - text.y) < 250);
}

/** A control or a text, as a line to read. */
export function lineOf(one) {
  const off = one.isOff ? ", grey" : "";
  const where = `${String(one.x).padStart(5)},${String(one.y).padEnd(5)}`;
  if (one.kind === undefined || one.kind === "text") return `${where}${one.text ?? one.name}`;
  const name = one.hasWords ? one.name : "an icon without words";
  if (one.kind === "box" || one.kind === "choice") return `${where}[${one.isOn ? "x" : " "}] ${name}${off}`;
  if (one.kind === "field" || one.kind === "list") return `${where}[${name}: ${one.isEmpty && one.value === "" ? "empty" : one.isEmpty ? `empty, it says “${one.value}”` : one.value}] ${one.kind}${off}`;
  return `${where}<${name}>${one.isOn ? ", on" : ""}${one.kind === "button" ? "" : ` ${one.kind}`}${off}`;
}

/** What shows, as lines to read, in the order of the window: each control once, not again by its words. */
export function linesOf({ texts, controls }) {
  const own = texts.filter((text) => !controls.some((one) => isSaidBy(text, one)));
  return [...own, ...controls].sort((a, b) => Math.round(a.y / 8) - Math.round(b.y / 8) || a.x - b.x).map(lineOf);
}
