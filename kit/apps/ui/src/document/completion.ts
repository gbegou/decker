// Completion after `@`: following what the person types to name an entry, a label or
// an acronym.
//
// The page is not a text field: the window does not see the text around the caret.
// It only knows what was typed since the `@`, which is all the completion needs.
// These functions keep that up to date; they hold no state themselves.
//
// A space does not end it: a paper is found by its author and its title ("@orbach foam"), a figure by words of its
// caption. It ends as soon as nothing fits what is typed after a space (`naming.svelte.ts`), so that a name left as it
// is in a sentence has no list over it.

/** What was typed after an `@`, while the completion is open. */
export interface Pending {
  typed: string;
}

/** The characters a name can be made of: letters, digits and a few signs. */
const NAME = /^[\p{L}\p{N}_:.\-]+$/u;

/**
 * The completion after some text was typed: `@` opens it, the characters of a name and a
 * space between two words extend what is looked for, anything else (a comma) closes it.
 */
export function afterTyping(pending: Pending | null, text: string): Pending | null {
  if (pending === null) return text === "@" ? { typed: "" } : null;
  const between = text === " " && pending.typed !== "" && !pending.typed.endsWith(" ");
  return between || NAME.test(text) ? { typed: pending.typed + text } : null;
}

/**
 * The completion after a key that is not a character. Backspace takes the last
 * character back, and closes the completion when it erases the `@` itself; any other
 * key (an arrow, Enter when nothing is offered) closes it.
 */
export function afterKey(pending: Pending | null, key: string): Pending | null {
  if (pending === null || key !== "Backspace" || pending.typed === "") return null;
  // `Array.from` cuts at characters, where `slice` could cut one in two.
  return { typed: Array.from(pending.typed).slice(0, -1).join("") };
}

/** How many characters before the caret an accepted offer replaces: the name and its `@`. */
export function typedLength(pending: Pending): number {
  return Array.from(pending.typed).length + 1;
}

/** The rank that is chosen after an arrow key, in a list of `count` offers. */
export function nextChoice(chosen: number, key: "ArrowUp" | "ArrowDown", count: number): number {
  if (count === 0) return 0;
  // The list goes round: up from the first offer is the last.
  return (chosen + (key === "ArrowDown" ? 1 : -1) + count) % count;
}

/**
 * The name being typed just before the caret in a formula: letters and digits, starting
 * with a letter, after one prefix and its dot if there is one (`blq.th`); empty when there
 * is none, or only one letter (every letter is a symbol). The dot is of the name, since the
 * offer that takes its place has the prefix too.
 */
export function nameBefore(source: string, caret: number): string {
  const name = /\p{L}[\p{L}\p{N}]*(?:\.[\p{L}\p{N}]*)?$/u.exec(source.slice(0, caret))?.[0] ?? "";
  return name.length > 1 ? name : "";
}
