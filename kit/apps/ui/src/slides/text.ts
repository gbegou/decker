// The notes of a slide in an ordinary field, and back.
//
// The notes are typed under the slide in an ordinary field (`parts/slides/Notes.svelte`),
// which holds characters only. What is more than characters is shown as it is written: a
// formula as `$x^2$`, a citation as `[@airy1841]`; what is written so becomes one. Styles
// are not shown, and are not lost: only the stretch that was changed is written again,
// everything around it stays the very same. The texts of the elements are typed on the
// slide itself (see `typing.ts`).

import type { CharStyle } from "../wire/CharStyle";
import type { Text } from "../wire/Text";
import { PLAIN } from "../document/plain";

/** One piece of a text: a run of characters or an atom, with its comments. */
type Inline = Text[number];

/** How a piece of the notes is shown in the field. */
function shownAs({ kind }: Inline): string {
  switch (kind.type) {
    case "Run":
      return kind.value.text;
    case "LineBreak":
      return "\n";
    case "Math":
      return `$${kind.value.source}$`;
    case "Citation":
      return `[${kind.value.items.map((item) => `@${item.key}`).join("; ")}]`;
    case "Reference":
      return `@${kind.value.label}`;
    case "Acronym":
      return kind.value.key;
    case "Note":
      return `(${notesShown(kind.value.content)})`;
    default:
      // An entry of the index prints nothing.
      return "";
  }
}

/** The notes of a slide as the field shows them. */
export function notesShown(text: Text): string {
  return text.map(shownAs).join("");
}

/** A run of characters in a style. */
const run = (text: string, style: CharStyle): Inline => ({ kind: { type: "Run", value: { text, style } }, revision: null, comments: [] });

/** Characters typed, as pieces: each line feed a line break. */
function typed(characters: string, style: CharStyle): Text {
  return characters.split("\n").flatMap((line, rank) => {
    const broken: Text = rank > 0 ? [{ kind: { type: "LineBreak" }, revision: null, comments: [] }] : [];
    return line === "" ? broken : [...broken, run(line, style)];
  });
}

/** How long the start (or, `fromEnd`, the end) that two strings share is, at most `most`. */
function shared(one: string, other: string, most: number, fromEnd: boolean): number {
  let length = 0;
  const at = (text: string) => (fromEnd ? text[text.length - 1 - length] : text[length]);
  while (length < most && at(one) === at(other)) length++;
  return length;
}

/** Joins runs side by side that have the same style and carry nothing else. */
function joined(text: Text): Text {
  const out: Text = [];
  for (const inline of text) {
    const last = out[out.length - 1];
    if (last?.kind.type === "Run" && inline.kind.type === "Run") {
      const same = (one: Inline) => JSON.stringify([one.kind.type === "Run" && one.kind.value.style, one.revision, one.comments]);
      if (same(last) === same(inline)) {
        const value = { ...last.kind.value, text: last.kind.value.text + inline.kind.value.text };
        out[out.length - 1] = { ...last, kind: { type: "Run", value } };
        continue;
      }
    }
    out.push(inline);
  }
  return out;
}

/** A formula or a citation as it is written in the field. */
const WRITTEN = /\$([^$\n]+)\$|\[(@[^\s[\];,]+(?:;\s*@[^\s[\];,]+)*)\]/g;

/**
 * A run with the formulas and citations written in it made what they are. A space beside a
 * dollar on its inner side, or nothing but a number between two, means money, as in the
 * texts of the document (`formula_closed` in `complete.rs`).
 */
function read(inline: Inline): Text {
  if (inline.kind.type !== "Run") return [inline];
  const { text, style } = inline.kind.value;
  const out: Text = [];
  let from = 0;
  for (const match of text.matchAll(WRITTEN)) {
    const [whole, source, entries] = match;
    if (source !== undefined && (source.trim() !== source || /^[\d.,]+$/.test(source))) continue;
    if (match.index > from) out.push({ ...inline, kind: { type: "Run", value: { text: text.slice(from, match.index), style } } });
    const items = (entries ?? "").split(";").map((entry) => ({ key: entry.trim().slice(1), prefix: "", locator: "" }));
    out.push({
      ...inline,
      kind: source !== undefined ? { type: "Math", value: { source } } : { type: "Citation", value: { items, form: "Parenthetical" } },
    });
    from = match.index + whole.length;
  }
  if (from < text.length) out.push({ ...inline, kind: { type: "Run", value: { text: text.slice(from), style } } });
  return out;
}

/** The notes after the field that showed them was changed to hold `value`. */
export function notesEdited(text: Text, value: string): Text {
  const shown = notesShown(text);
  const start = shared(shown, value, Math.min(shown.length, value.length), false);
  const kept = shared(shown, value, Math.min(shown.length, value.length) - start, true);
  const end = shown.length - kept;
  const [before, after]: [Text, Text] = [[], []];
  let at = 0;
  for (const inline of text) {
    const piece = shownAs(inline);
    const [from, to] = [at, at + piece.length];
    at = to;
    if (to <= start) before.push(inline);
    else if (from >= end) after.push(inline);
    else {
      // Cut by the change: a run keeps its style; an atom is what is left of its writing.
      const part = (characters: string): Text => {
        if (characters === "") return [];
        if (inline.kind.type !== "Run") return typed(characters, PLAIN);
        return [{ ...inline, kind: { type: "Run", value: { ...inline.kind.value, text: characters } } }];
      };
      before.push(...part(piece.slice(0, Math.max(start - from, 0))));
      after.push(...part(piece.slice(Math.max(end - from, 0))));
    }
  }
  const last = before[before.length - 1];
  const style = last?.kind.type === "Run" ? last.kind.value.style : PLAIN;
  const all = joined([...before, ...typed(value.slice(start, value.length - kept), style), ...after]);
  // The formulas of the lines changed are read; the other lines are left as they were.
  const first = value.lastIndexOf("\n", start - 1) + 1;
  const next = value.indexOf("\n", value.length - kept);
  let place = 0;
  return all.flatMap((inline) => {
    const from = place;
    place += shownAs(inline).length;
    return from >= first && place <= (next < 0 ? value.length : next) ? read(inline) : [inline];
  });
}

/**
 * A place of the notes (characters counted, an atom as one) as the place in the field
 * (characters counted, an atom as long as it is written).
 */
export function placeInField(text: Text, place: number): number {
  let left = place;
  let shown = 0;
  for (const inline of text) {
    const length = Array.from(shownAs(inline)).length;
    const counted = inline.kind.type === "Run" ? length : 1;
    if (left < counted) return shown + (inline.kind.type === "Run" ? left : 0);
    left -= counted;
    shown += length;
  }
  return shown;
}
