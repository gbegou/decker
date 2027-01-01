// Measures what a window shows, for what a person sees at once and a program does not say: words cut
// or running out of their button, controls on top of each other or too small, buttons without a name.
// Used by `walk.mjs --measure`.
//
// `lengthened` makes the words of the interface as long as German ones: what is cut then would be cut in
// a translation.

/** Runs in the page: what is cut, covered, small or without a name, as lines to read, each once. */
function measure() {
  const found = new Set();
  const skipped = ".sheet, .sheet *, svg.overlay, svg.overlay *, .cm-editor *, [inert] *";
  const name = (element) => {
    const parts = [];
    for (let one = element; one && parts.length < 3; one = one.parentElement) {
      const words = [...one.classList].filter((word) => !word.startsWith("svelte-")).map((word) => `.${word}`).join("");
      parts.unshift(one.localName + words);
    }
    return parts.join(" > ");
  };
  const say = (kind, element, more) => found.add(`${kind}: ${name(element)} ${more}`);
  const style = (element) => getComputedStyle(element);
  const isSeen = (element) => {
    const box = element.getBoundingClientRect();
    return box.width > 1 && box.height > 1 && element.checkVisibility({ opacityProperty: true, visibilityProperty: true });
  };
  /** The nearest boxes that cut what goes out of them; the search ends at one that scrolls that way. */
  const cutters = function* (element) {
    for (let one = element; one && one !== document.documentElement; one = one.parentElement) {
      const { overflowX, position } = style(one);
      if (overflowX === "auto" || overflowX === "scroll") return;
      if (overflowX !== "visible") yield one;
      if (position === "fixed") return;
    }
    yield document.documentElement;
  };
  const short = (text) => `"${text.trim().replace(/\s+/g, " ").slice(0, 40)}"`;
  const tip = (element) => element.closest("[data-tip], [data-tip-shown]");

  for (const element of document.body.querySelectorAll("*")) {
    if (element.matches(skipped) || !isSeen(element)) continue;
    const texts = [...element.childNodes].filter((node) => node.nodeType === Node.TEXT_NODE && node.data.trim());
    for (const node of texts) {
      const range = document.createRange();
      range.selectNodeContents(node);
      const text = range.getBoundingClientRect();
      if (text.width < 1) continue;
      for (const box of cutters(element)) {
        const edge = box.getBoundingClientRect();
        // A name read by screen readers only is one pixel wide.
        if (edge.width <= 1) break;
        const by = Math.max(edge.left - text.left, text.right - edge.right);
        if (by > 1) {
          say(tip(element) ? "shortened, with a tooltip" : "cut", element, `${short(node.data)} by ${Math.round(by)} px`);
          break;
        }
      }
      const button = element.closest("button, [role=tab], label.button, th");
      if (button && !button.matches(".sheet *")) {
        const edge = button.getBoundingClientRect();
        const by = Math.max(edge.left - text.left, text.right - edge.right, edge.top - text.top - 2, text.bottom - edge.bottom - 2);
        // What a box inside the button shortens stays in the button.
        const cutter = cutters(element).next().value;
        const isKept = cutter && cutter !== button && button.contains(cutter);
        if (by > 1 && !isKept) say("out of its button", element, `${short(node.data)} by ${Math.round(by)} px`);
      }
    }
    if (element.matches("select")) {
      const pen = document.createElement("canvas").getContext("2d");
      const { font, paddingLeft, paddingRight } = style(element);
      pen.font = font;
      const text = element.selectedOptions[0]?.text ?? "";
      // The arrow of the list takes some of the width where the padding has no room for it.
      const room = element.clientWidth - parseFloat(paddingLeft) - Math.max(parseFloat(paddingRight), 16);
      const by = pen.measureText(text).width - room;
      if (by > 1) say(tip(element) ? "shortened, with a tooltip" : "cut", element, `${short(text)} by ${Math.round(by)} px`);
    }
    if (element.matches("input:not([type=checkbox], [type=radio], [type=range], [type=color])")) {
      const kept = element.value || element.placeholder;
      if (kept && element.scrollWidth > element.clientWidth + 1 && document.activeElement !== element) say("field too narrow", element, short(kept));
    }
  }

  /** What of a control is in sight: what its panels, which scroll, leave of it. */
  const inSight = (element) => {
    const { left, top, right, bottom } = element.getBoundingClientRect();
    const box = { left, top, right, bottom };
    for (let one = element.parentElement; one && one !== document.body; one = one.parentElement) {
      if (style(one).overflowX === "visible") continue;
      const edge = one.getBoundingClientRect();
      box.left = Math.max(box.left, edge.left);
      box.top = Math.max(box.top, edge.top);
      box.right = Math.min(box.right, edge.right);
      box.bottom = Math.min(box.bottom, edge.bottom);
    }
    return box;
  };
  /** Whether an element stays in sight while its panel scrolls under it. */
  const isSticky = (element) => {
    for (let one = element; one; one = one.parentElement) if (style(one).position === "sticky") return true;
    return false;
  };
  const over = "[role=menu], [role=dialog], [role=alertdialog], .menu-box, .toast";
  const controls = [...document.body.querySelectorAll("button, a[href], input, select, textarea, [role=button], [role=tab], [role=menuitem], summary")]
    .filter((one) => !one.matches(skipped) && isSeen(one))
    // A label around a field is part of what can be clicked.
    .map((element) => ({ element, target: element.closest("label") ?? element, layer: element.closest(over) }))
    .map((one) => ({ ...one, box: inSight(one.target), sticky: isSticky(one.target) }))
    .filter(({ box }) => box.right - box.left > 2 && box.bottom - box.top > 2);
  const words = (element) => short(element.ariaLabel || element.textContent || "");
  for (const { element, target, box, layer } of controls) {
    const known = element.ariaLabel || element.labels?.length || element.getAttribute("aria-labelledby") || element.textContent.trim() || element.placeholder;
    if (!known) say("no name", element, "");
    // WCAG 2.2, 2.5.8: 24 px, or as much room around it: a circle of 24 px on it that meets no other target.
    const { width, height } = target.getBoundingClientRect();
    if (width >= 23.5 && height >= 23.5) continue;
    // Half scrolled out, it is judged once it is whole in sight.
    if (box.right - box.left < width - 1 || box.bottom - box.top < height - 1) continue;
    const middle = [(box.left + box.right) / 2, (box.top + box.bottom) / 2];
    const close = controls.find((other) => {
      if (other.target === target || other.layer !== layer) return false;
      const aside = Math.max(other.box.left - middle[0], 0, middle[0] - other.box.right);
      const above = Math.max(other.box.top - middle[1], 0, middle[1] - other.box.bottom);
      return Math.hypot(aside, above) < 11.5;
    });
    if (close) say("small", element, `${Math.round(width)} × ${Math.round(height)} ${words(element)} beside ${words(close.element)}`);
  }
  controls.forEach((one, rank) => {
    for (const other of controls.slice(rank + 1)) {
      if (one.layer !== other.layer || one.sticky !== other.sticky || one.target.contains(other.target) || other.target.contains(one.target)) continue;
      const wide = Math.min(one.box.right, other.box.right) - Math.max(one.box.left, other.box.left);
      const high = Math.min(one.box.bottom, other.box.bottom) - Math.max(one.box.top, other.box.top);
      if (wide > 2 && high > 2) say("on top of another", other.element, `${words(other.element)} over ${words(one.element)}`);
    }
  });
  return [...found];
}

/** What a page shows badly. */
export const badOf = (page) => page.evaluate(measure);

/** The words a text of the table becomes: longer by what a translation into German usually adds. */
function longer({ fixed, holes }) {
  /** Each word grows; short texts grow most. */
  const grow = (text) => {
    const by = text.length <= 10 ? 0.6 : text.length <= 20 ? 0.5 : text.length <= 40 ? 0.4 : 0.3;
    return text.replace(/\p{L}{3,}/gu, (word) => word + "ungsverfahren".slice(0, Math.max(1, Math.round(word.length * by))));
  };
  const known = new Set(fixed);
  const patterns = holes.map((text) => new RegExp(text, "u"));
  const isWord = (text) => known.has(text) || patterns.some((pattern) => pattern.test(text));
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  const nodes = [];
  while (walker.nextNode()) nodes.push(walker.currentNode);
  globalThis.deckerShort = [];
  for (const node of nodes) {
    const text = node.data.trim();
    if (!text || node.parentElement.closest(".sheet, .cm-editor, script, style, textarea")) continue;
    if (!isWord(text)) continue;
    globalThis.deckerShort.push([node, node.data]);
    node.data = node.data.replace(text, () => grow(text));
  }
  for (const field of document.querySelectorAll("input[placeholder], textarea[placeholder]")) {
    if (!known.has(field.placeholder)) continue;
    globalThis.deckerShort.push([field, field.placeholder]);
    field.placeholder = grow(field.placeholder);
  }
}

/** The words a text of the table becomes in a translation (`translationOf`). */
function inTranslation({ fixed, holes }) {
  const known = new Map(fixed);
  const patterns = holes.map(([pattern, names, text]) => [new RegExp(pattern, "u"), names, text]);
  const translate = (text) => {
    if (known.has(text)) return known.get(text);
    for (const [pattern, names, translation] of patterns) {
      const found = pattern.exec(text);
      if (!found) continue;
      const values = Object.fromEntries(names.map((name, at) => [name, found[at + 1]]));
      // What fills a hole may be a text of the table itself: "Undo Bold".
      return translation.replace(/\{(\w+)(?:\|([^|{}]*)\|([^|{}]*))?\}/g, (_, name, one, more) =>
        one === undefined ? (known.get(values[name]) ?? values[name] ?? "") : Number(values[name]) < 2 ? one : more);
    }
    return null;
  };
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  const nodes = [];
  while (walker.nextNode()) nodes.push(walker.currentNode);
  globalThis.deckerShort = [];
  for (const node of nodes) {
    const text = node.data.trim();
    if (!text || node.parentElement.closest(".sheet, .cm-editor, script, style, textarea")) continue;
    const translation = translate(text);
    if (!translation) continue;
    globalThis.deckerShort.push([node, node.data]);
    node.data = node.data.replace(text, () => translation);
  }
  for (const field of document.querySelectorAll("input[placeholder], textarea[placeholder]")) {
    const translation = translate(field.placeholder);
    if (!translation) continue;
    globalThis.deckerShort.push([field, field.placeholder]);
    field.placeholder = translation;
  }
}

/** Puts the words back as they were, so that a scene finds its buttons by their names. */
function asBefore() {
  for (const [node, text] of globalThis.deckerShort ?? []) {
    if (node.nodeType === Node.TEXT_NODE) node.data = text;
    else node.placeholder = text;
  }
}

/** Texts of the table of words (`en.ts`), as `lengthened` looks for them in a window. */
export function wordsOf(table) {
  const texts = Object.values(table).filter(({ kind }) => kind !== "name").map(({ text }) => text);
  const escaped = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const pattern = (text) =>
    `^${text.split(/(\{\w+(?:\|[^|{}]*\|[^|{}]*)?\})/).map((part) => {
      const choice = /^\{\w+\|([^|{}]*)\|([^|{}]*)\}$/.exec(part);
      if (choice) return `(?:${escaped(choice[1])}|${escaped(choice[2])})`;
      return /^\{\w+\}$/.test(part) ? "[^]+" : escaped(part);
    }).join("")}$`;
  return {
    fixed: texts.filter((text) => !text.includes("{")),
    // A text that is all hole would find anything.
    holes: texts.filter((text) => text.includes("{") && /\p{L}{3}/u.test(text.replace(/\{[^{}]*\}/g, ""))).map(pattern),
  };
}

/** The entries of a file of translations (`readPo`), as `translated` looks for them in a window. */
export function translationOf(entries) {
  const done = entries.filter(({ english, text }) => english && text);
  const escaped = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const pattern = ({ english, text }) => {
    const names = [];
    const parts = english.split(/(\{\w+(?:\|[^|{}]*\|[^|{}]*)?\})/).map((part) => {
      const choice = /^\{\w+\|([^|{}]*)\|([^|{}]*)\}$/.exec(part);
      if (choice) return `(?:${escaped(choice[1])}|${escaped(choice[2])})`;
      const hole = /^\{(\w+)\}$/.exec(part);
      if (!hole) return escaped(part);
      names.push(hole[1]);
      return "([^]+?)";
    });
    return [`^${parts.join("")}$`, names, text];
  };
  return {
    fixed: done.filter(({ english }) => !english.includes("{")).map(({ english, text }) => [english, text]),
    holes: done.filter(({ english }) => english.includes("{") && /\p{L}{3}/u.test(english.replace(/\{[^{}]*\}/g, ""))).map(pattern),
  };
}

/** Does something while the words of the window are translated. The scenes go on finding their buttons in English. */
export async function translated(page, translation, act) {
  await page.evaluate(inTranslation, translation);
  try {
    return await act();
  } finally {
    await page.evaluate(asBefore);
  }
}

/** Does something while the words of the window are as long as German ones. */
export async function lengthened(page, words, act) {
  await page.evaluate(longer, words);
  try {
    return await act();
  } finally {
    await page.evaluate(asBefore);
  }
}

/**
 * Goes through a window with Tab, and says what cannot be seen on the way: a control without a ring, or
 * reached while out of sight, and a way that jumps back up a panel. At most `most` steps.
 */
export async function wayOf(page, most = 160) {
  const found = new Set();
  await page.evaluate(() => (globalThis.deckerWay = { seen: new Set(), last: null }));
  for (let step = 0; step < most; step += 1) {
    await page.keyboard.press("Tab");
    const said = await page.evaluate(() => {
      const way = globalThis.deckerWay;
      const element = document.activeElement;
      if (!element || element === document.body) return { said: null, end: way.seen.size > 0 && way.last === null };
      if (way.seen.has(element)) return { end: true };
      way.seen.add(element);
      for (const moving of document.getAnimations()) if (moving instanceof CSSTransition) moving.finish();
      const box = element.getBoundingClientRect();
      const ringed = (one) => {
        const { outlineStyle, outlineWidth, boxShadow } = getComputedStyle(one);
        return (outlineStyle !== "none" && parseFloat(outlineWidth) > 0) || boxShadow !== "none";
      };
      const words = [...element.classList].filter((word) => !word.startsWith("svelte-")).map((word) => `.${word}`).join("");
      const parent = element.parentElement ? `${element.parentElement.localName}${[...element.parentElement.classList].filter((word) => !word.startsWith("svelte-")).map((word) => `.${word}`).join("")} > ` : "";
      const name = `${parent}${element.localName}${words} "${(element.ariaLabel || element.textContent || element.placeholder || "").trim().slice(0, 30)}"`;
      const pane = element.closest("[data-pane], [role=dialog], header, footer, nav, aside, main");
      const said = [];
      if (!ringed(element) && !ringed(element.parentElement) && !element.matches(".cm-content, iframe")) said.push(`no ring: ${name}`);
      const at = document.elementFromPoint(Math.min(Math.max(box.left + box.width / 2, 0), innerWidth - 1), Math.min(Math.max(box.top + box.height / 2, 0), innerHeight - 1));
      const outside = box.width < 1 || box.right < 1 || box.bottom < 1 || box.left > innerWidth - 1 || box.top > innerHeight - 1;
      if (outside || !(at && (element.contains(at) || at.contains(element) || element.closest("label")?.contains(at)))) said.push(`out of sight: ${name}`);
      // Where the last one is now: the panel may have scrolled to show this one.
      const last = way.last?.element.getBoundingClientRect();
      if (last && way.last.pane === pane && box.bottom < last.top - 40 && box.left < last.right) said.push(`back up: ${name} after ${way.last.name}`);
      way.last = { pane, name, element };
      return { said };
    });
    for (const one of said.said ?? []) found.add(one);
    if (said.end) break;
  }
  return [...found];
}
