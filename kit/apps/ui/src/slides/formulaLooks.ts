// The look of a formula on a slide: displayed as one on a line of its own, and part of it in a color.
//
// Both are Typst functions around the formula, `display(sum_i x_i)` and `text(fill: #theme.accent, x)`, so nothing
// else has to be stored. PowerPoint files are read into the same forms (`decker-convert/src/math/looks.rs`).

/** A stretch of a source. */
export interface Stretch {
  start: number;
  end: number;
}

/** Part of a formula in a color. */
export interface Colored extends Stretch {
  /** The color, as it is written: `#theme.accent`. */
  color: string;
  /** What is in it. */
  body: Stretch;
}

/** A sign of a formula that is neither escaped nor in quotes, and how many parentheses are open around it. */
interface Sign {
  at: number;
  sign: string;
  depth: number;
}

/** The signs of a formula. A line break (a backslash before a space) is one. */
function signsOf(source: string): Sign[] {
  const signs: Sign[] = [];
  let [depth, quoted] = [0, false];
  for (let at = 0; at < source.length; at++) {
    const sign = source[at]!;
    if (sign === "\\") {
      if (!quoted && /^\s?$/.test(source.slice(at + 1, at + 2))) signs.push({ at, sign, depth });
      else at++;
    } else if (sign === '"') quoted = !quoted;
    else if (!quoted) {
      if (sign === ")") depth = Math.max(depth - 1, 0);
      signs.push({ at, sign, depth });
      if (sign === "(") depth++;
    }
  }
  return signs;
}

/** What is between the parentheses of `name(…)`, when a text is this and nothing else. */
function inCall(text: string, name: string): string | null {
  if (!text.startsWith(`${name}(`)) return null;
  const close = signsOf(text).find((one) => one.sign === ")" && one.depth === 0);
  return close?.at === text.length - 1 ? text.slice(name.length + 1, -1) : null;
}

/** Does something to each line of a formula, and to each side of its alignment points: no call can hold those. */
function inEachCell(source: string, put: (cell: string) => string): string {
  let [out, from] = ["", 0];
  const flush = (to: number, after: string) => {
    const cell = source.slice(from, to).trim();
    out += (cell === "" ? "" : put(cell)) + after;
    from = to + 1;
  };
  for (const { at, sign, depth } of signsOf(source)) {
    if (depth > 0) continue;
    if (sign === "&") flush(at, " & ");
    if (sign === "\\") flush(at, " \\\n");
  }
  flush(source.length, "");
  return out.trim();
}

/** A formula as the argument of a function: what would end the argument is escaped. */
function asArgument(source: string): string {
  const ends = signsOf(source).filter((one) => one.depth === 0 && (one.sign === "," || one.sign === ";"));
  // `f: x` names an argument.
  const named = /^[\p{L}\p{N}_-]+\s*(?=:)/u.exec(source);
  const places = [...ends.map((one) => one.at), ...(named ? [named[0].length] : [])].sort((a, b) => b - a);
  return places.reduce((text, at) => `${text.slice(0, at)}\\${text.slice(at)}`, source);
}

/** The formula that was given to a function: [`asArgument`] undone. */
function fromArgument(text: string): string {
  return text.replace(/\\(.)|"[^"]*"/gsu, (all, sign: string | undefined) => (sign && ",;:".includes(sign) ? sign : all));
}

/** The body of a cell that is all in a color, and what is around it. */
function inColor(cell: string): { before: string; body: string } | null {
  const inside = inCall(cell, "text");
  const comma = inside === null ? undefined : signsOf(inside).find((one) => one.sign === "," && one.depth === 0);
  if (inside === null || !comma || !/^\s*fill\s*:/.test(inside)) return null;
  return { before: `text(${inside.slice(0, comma.at)}, `, body: inside.slice(comma.at + 1).trim() };
}

/** Whether a cell is displayed, in a color or not. */
function cellIsDisplayed(cell: string): boolean {
  const colored = inColor(cell);
  return colored ? cellIsDisplayed(colored.body) : inCall(cell, "display") !== null;
}

/** Whether all of a formula is set as one on a line of its own is. */
export function isDisplayed(source: string): boolean {
  let [some, all] = [false, true];
  inEachCell(source, (cell) => {
    some = true;
    all &&= cellIsDisplayed(cell);
    return cell;
  });
  return some && all;
}

/** A formula set as one on a line of its own is, wherever it stands: large, the limits over and under. */
export function displayed(source: string): string {
  return inEachCell(source, (cell) => (cellIsDisplayed(cell) ? cell : `display(${asArgument(cell)})`));
}

/** The formula as it was before [`displayed`]. */
export function notDisplayed(source: string): string {
  const plain = (cell: string): string => {
    const colored = inColor(cell);
    if (colored) return cellIsDisplayed(cell) ? `${colored.before}${plainArgument(colored.body)})` : cell;
    const inside = inCall(cell, "display");
    return inside === null ? cell : fromArgument(inside).trim();
  };
  // In the call of a color, what ends an argument stays escaped.
  const plainArgument = (body: string) => (inColor(body) ? plain(body) : (inCall(body, "display") ?? body).trim());
  return inEachCell(source, plain);
}

/** The smallest part in a color around a stretch of a formula. */
export function colorAround(source: string, { start, end }: Stretch): Colored | null {
  let found: Colored | null = null;
  for (const call of source.matchAll(/(?<![\p{L}\p{N}_.#-])text\(/gu)) {
    const close = signsOf(source.slice(call.index)).find((one) => one.sign === ")" && one.depth === 0);
    if (!close || call.index > start || call.index + close.at + 1 < end) continue;
    const whole = source.slice(call.index, call.index + close.at + 1);
    const colored = inColor(whole);
    if (!colored) continue;
    const body = { start: call.index + whole.length - 1 - colored.body.length, end: call.index + whole.length - 1 };
    const color = colored.before.replace(/^text\(\s*fill\s*:\s*/, "").replace(/,\s*$/, "").trim();
    found = { start: call.index, end: call.index + whole.length, color, body };
  }
  return found;
}

/** The stretch widened to whole names, with the parentheses and the quotes it opens closed in it. */
function whole(source: string, stretch: Stretch): Stretch {
  let { start, end } = stretch;
  while (start < end && /\s/.test(source[start]!)) start++;
  while (end > start && /\s/.test(source[end - 1]!)) end--;
  if (start === end) return { start: 0, end: source.length };
  const inName = (at: number) => /[\p{L}\p{N}.]/u.test(source[at] ?? "");
  const closed = () => {
    const part = source.slice(start, end);
    let depth = 0;
    for (const { sign } of signsOf(part)) {
      depth += sign === "(" ? 1 : sign === ")" ? -1 : 0;
      if (depth < 0) return -1;
    }
    return part.replace(/\\./gs, "").split('"').length % 2 === 0 ? 1 : depth;
  };
  // A parenthesis closed and not opened is looked for on the left, one left open on the right.
  for (;;) {
    while (start > 0 && inName(start - 1) && inName(start)) start--;
    while (end < source.length && inName(end) && inName(end - 1)) end++;
    // A function has its arguments with it.
    if (source[end] === "(" && /[\p{L}\p{N}]{2}$/u.test(source.slice(start, end))) end++;
    const open = closed();
    // The parentheses of a function are not in a color without its name.
    if (open === 0 && source[start] === "(" && start > 0 && inName(start - 1)) start--;
    else if (open === 0) break;
    else if (open < 0 && start > 0) start--;
    else if (open > 0 && end < source.length) end++;
    else return { start: 0, end: source.length };
  }
  // The parentheses of a fraction or an exponent are not printed: they stay around the color.
  const group = source[start] === "(" && source[end - 1] === ")";
  const beside = /[/^_]\s*$/.test(source.slice(0, start)) || /^\s*\//.test(source.slice(end));
  return group && beside ? { start: start + 1, end: end - 1 } : { start, end };
}

/**
 * A formula with a stretch of it in a color, written as in Typst (`#theme.accent`); all of it when the stretch is
 * empty. A part already in a color takes the new one.
 */
export function colored(source: string, stretch: Stretch, color: string): string {
  const around = colorAround(source, stretch);
  const put = ({ start, end }: Stretch, by: string) => source.slice(0, start) + by + source.slice(end);
  const same = around && (stretch.start === stretch.end || stretch.start <= around.body.start && stretch.end >= around.body.end);
  if (around && same) return put(around, `text(fill: ${color}, ${source.slice(around.body.start, around.body.end)})`);
  const part = whole(source, stretch);
  return put(part, inEachCell(source.slice(part.start, part.end), (cell) => `text(fill: ${color}, ${asArgument(cell)})`));
}

/** A formula without the color around a stretch of it. */
export function uncolored(source: string, stretch: Stretch): string {
  const around = colorAround(source, stretch);
  if (!around) return source;
  const body = fromArgument(source.slice(around.body.start, around.body.end));
  return source.slice(0, around.start) + body + source.slice(around.end);
}
