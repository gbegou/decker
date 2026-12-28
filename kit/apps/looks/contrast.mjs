// Measures the contrast of what a window shows, as it is drawn: `theme.test.ts` checks the pairs of
// colors one by one, this finds the pairs nobody thought of (a gray text on a chosen line, an icon on a
// colored band, half-transparent letters). Used by `walk.mjs --contrast`.
//
// WCAG 2.1 AA: 4.5 for text, 3 for large text, for icons and for the edge of a field. What cannot be used at
// the moment (a gray button) is exempt, and so is what is on the page or the slide, which the person
// colors.

/** Runs in the page: what is too weak, as lines to read, each once. */
function measure() {
  // A button on its way from one color to another, or a box that is appearing, is judged by where it arrives.
  for (const moving of document.getAnimations()) if (moving.effect.getComputedTiming().endTime !== Infinity) moving.finish();
  const canvas = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
  const known = new Map();
  /** Any CSS color as red, green, blue and alpha. */
  const color = (text) => {
    if (!known.has(text)) {
      canvas.clearRect(0, 0, 1, 1);
      canvas.fillStyle = text;
      canvas.fillRect(0, 0, 1, 1);
      const [red, green, blue, alpha] = canvas.getImageData(0, 0, 1, 1).data;
      known.set(text, [red, green, blue, alpha / 255]);
    }
    return known.get(text);
  };
  const over = (top, under, opacity = 1) => {
    const alpha = top[3] * opacity;
    return [0, 1, 2].map((at) => top[at] * alpha + under[at] * (1 - alpha));
  };
  const luminance = (of) => {
    const [red, green, blue] = of.map((part) => (part / 255 <= 0.04045 ? part / 255 / 12.92 : ((part / 255 + 0.055) / 1.055) ** 2.4));
    return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
  };
  const contrast = (one, other) => {
    const [low, high] = [luminance(one), luminance(other)].sort((a, b) => a - b);
    return (high + 0.05) / (low + 0.05);
  };
  /** How much of an element shows, with the elements it is in. */
  const opacityOf = (element) => {
    let opacity = 1;
    for (let one = element; one; one = one.parentElement) opacity *= Number(getComputedStyle(one).opacity);
    return opacity;
  };
  /** What is behind an element at a point; `null` when a picture is, or when something covers it. */
  const behind = (element, x, y, own) => {
    const stack = document.elementsFromPoint(x, y);
    const at = stack.findIndex((one) => one === element || element.contains(one));
    if (at < 0) return null;
    let ground = [255, 255, 255];
    for (const one of stack.slice(own ? stack.indexOf(element) : stack.indexOf(element) + 1).reverse()) {
      if (one.matches("img, video, canvas, .sheet, .sheet *")) return null;
      ground = over(color(getComputedStyle(one).backgroundColor), ground, opacityOf(one));
    }
    // What is in front of it and has a color covers it: a box over the window.
    const front = stack.slice(0, at).filter((one) => !element.contains(one) && !one.contains(element));
    return front.some((one) => color(getComputedStyle(one).backgroundColor)[3] > 0) ? null : ground;
  };
  const name = (element) => {
    const parts = [];
    for (let one = element; one && parts.length < 3; one = one.parentElement) {
      const words = [...one.classList].filter((word) => !word.startsWith("svelte-")).map((word) => `.${word}`).join("");
      parts.unshift(one.localName + words);
    }
    return parts.join(" > ");
  };
  const weak = new Map();
  const judge = (element, what, ink, x, y, least, own) => {
    const ground = behind(element, x, y, own);
    if (!ground) return;
    const found = contrast(over(ink, ground, opacityOf(element)), ground);
    if (found < least - 0.005) weak.set(`${name(element)} ${what}`, `${found.toFixed(2)} of ${least}: ${name(element)} ${what}`);
  };
  const usable = (element) => !element.closest(":disabled, [aria-disabled=true], [inert]");
  for (const element of document.body.querySelectorAll("*")) {
    if (!usable(element) || element.closest(".sheet, svg.overlay")) continue;
    const style = getComputedStyle(element);
    const box = element.getBoundingClientRect();
    // A button that shows under the pointer only is judged when it shows.
    if (style.visibility === "hidden" || opacityOf(element) < 0.05 || box.width < 2 || box.height < 2) continue;
    const words = [...element.childNodes].find((node) => node.nodeType === Node.TEXT_NODE && node.data.trim());
    if (words) {
      const range = document.createRange();
      range.selectNodeContents(words);
      const line = range.getClientRects()[0];
      const large = parseFloat(style.fontSize) >= 24 || (parseFloat(style.fontSize) >= 18.66 && Number(style.fontWeight) >= 700);
      if (line) judge(element, `"${words.data.trim().slice(0, 24)}"`, color(style.color), line.left + line.width / 2, line.top + line.height / 2, large ? 3 : 4.5, true);
    }
    const middle = [box.left + box.width / 2, box.top + box.height / 2];
    if (element.matches("input:not([type=checkbox], [type=radio], [type=range]), textarea, select")) {
      judge(element, "its text", color(style.color), ...middle, 4.5, true);
      if (element.placeholder && !element.value) judge(element, "its example", color(getComputedStyle(element, "::placeholder").color), ...middle, 4.5, true);
      if (parseFloat(style.borderTopWidth) > 0) judge(element, "its edge", color(style.borderTopColor), box.left + 1, middle[1], 3, false);
    }
    if (element.localName === "svg" && element.closest("button, a, [role=button], [role=menuitem], label, summary")) {
      const drawn = [style.stroke, style.color].find((one) => one && one !== "none");
      if (drawn) judge(element, "its lines", color(drawn), ...middle, 3, true);
    }
  }
  return [...weak.values()];
}

/** What a page shows with too little contrast. */
export const weakOf = (page) => page.evaluate(measure);
