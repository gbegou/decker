// Fields of the panels that lose nothing typed in them.
//
// The browser says that a field changed only when the person leaves it, and only when its characters are
// still the ones typed. On a slow machine the answer to a change made a moment before arrives meanwhile and
// puts the value from before in the field: what was typed is lost without a word. And a save asked with the
// keyboard still in the field knows nothing of it.
//
// Here what is typed stays until it is sent. It is sent when the person leaves the field, and before
// anything that reads the document (saving, undoing, a version: see `Unsent`).
//
// It is put on the field itself, in place of `value` and `onchange`, so that a panel keeps its markup and
// its styles:
//
//     const kept = keptFields();
//     <input {@attach kept(() => picture.alt, (typed) => change({ alt: typed }))} />

import { getContext, setContext, untrack } from "svelte";
import type { Attachment } from "svelte/attachments";
import { on } from "svelte/events";
import { Unsent } from "./unsent";

/** How long the value the session gives may still be the one from before what was sent, in milliseconds. */
export const PATIENCE = 2000;

/** A field one types in. */
export type Typed = HTMLInputElement | HTMLTextAreaElement;

/** What a field may say besides its value and where it goes. */
export interface KeptOptions {
  /** What the field is about, by a name: what is typed goes there, even if the panel shows another by then. */
  of?: () => string;
  /** Hears the characters in the field at each change of them, sent or not. */
  seen?: (now: string) => void;
}

/**
 * Sends what was typed: the characters, what they are about (`KeptOptions.of`), the field. It may give what the
 * session will make of them (the number kept between its bounds), which the field shows at once; or `false` when
 * they are not taken (no number): the field is then left as it is.
 */
export type Send = (typed: string, of: string, field: Typed) => string | boolean | void;

/** Makes a field keep what is typed: `value` is what the session says it holds. */
export type Kept = (value: () => string | number | null | undefined, send: Send, options?: KeptOptions) => Attachment<Typed>;

const UNSENT = Symbol("the fields that hold something back");

/** Says, for the panels inside a component, which fields of the window hold something back. */
export function provideUnsent(unsent: () => Unsent): void {
  setContext(UNSENT, unsent);
}

/** The fields of the window that hold something back; alone, those of a component outside a document. */
export function unsentFields(): Unsent {
  const given = getContext<(() => Unsent) | undefined>(UNSENT);
  return given ? untrack(given) : new Unsent();
}

/** What makes the fields of a component keep what is typed in them. Called as the component is made. */
export function keptFields(): Kept {
  const unsent = unsentFields();
  return (value, send, options = {}) =>
    (field) =>
      keep(field, unsent, () => String(value() ?? ""), send, options);
}

/** What one field holds, and when it is sent. */
class Keeping {
  /** What was typed and not sent: the characters, where they go, and what the field had before. */
  private typed: { of: string; text: string; before: string } | null = null;
  /** What was sent, until the session says it back. */
  private sent: string | null = null;
  private patience: ReturnType<typeof setTimeout> | undefined;

  constructor(
    private readonly field: Typed,
    private readonly unsent: Unsent,
    private readonly value: () => string,
    private readonly to: Send,
    private readonly options: KeptOptions,
  ) {}

  /** Whether something typed waits to be sent; the same characters typed again change nothing. */
  readonly holds = (): boolean => this.typed !== null && this.typed.text !== this.typed.before;

  /** The person typed. */
  readonly noted = (): void => {
    const text = this.field.value;
    this.typed = { of: this.options.of?.() ?? "", text, before: this.typed?.before ?? this.sent ?? this.value() };
    this.options.seen?.(text);
    this.unsent.noted();
  };

  /** Sends what was typed, if something was. */
  readonly send = (): void => {
    if (this.typed === null) return;
    const { of, text, before } = this.typed;
    this.typed = null;
    if (text !== before) {
      this.awaits(text);
      const kept = this.to(text, of, this.field);
      if (kept === false) this.awaits(null);
      if (typeof kept === "string") this.becomes(kept);
    }
    this.unsent.noted();
  };

  /** What was sent was kept with other characters: they are shown, and awaited. */
  private becomes(kept: string): void {
    if (kept === this.sent) return;
    this.awaits(kept);
    this.field.value = kept;
    this.options.seen?.(kept);
  }

  /** Takes note of what was sent, or that nothing is awaited any more. */
  awaits(words: string | null): void {
    clearTimeout(this.patience);
    this.sent = words;
    if (words === null) return;
    // The session may keep other characters (without the spaces around them), or refuse them.
    this.patience = setTimeout(() => {
      this.awaits(null);
      this.show(this.value());
    }, PATIENCE);
  }

  /** Has the field show what the session says, unless it is from before what was typed here. */
  show(value: string): void {
    if (this.typed !== null || (this.sent !== null && this.sent !== value)) return;
    this.awaits(null);
    if (this.field.value !== value) this.fill(value);
    this.options.seen?.(value);
  }

  /**
   * Puts a value in the field. A person who has just come in it, with all of it selected, is about to replace
   * it: the new characters are selected too, or what is typed would go after them. A field of numbers does not
   * say what is selected: one that has the keyboard and where nothing was typed is taken as selected.
   */
  private fill(value: string): void {
    const { field } = this;
    const here = field.ownerDocument.activeElement === field;
    const whole = here && (field.selectionStart === null || (field.selectionStart === 0 && field.selectionEnd === field.value.length));
    field.value = value;
    if (whole) field.select();
  }
}

/** Keeps what is typed in a field while it is on the page. */
function keep(field: Typed, unsent: Unsent, value: () => string, send: Send, options: KeptOptions): () => void {
  const keeping = new Keeping(field, unsent, value, send, options);
  // At once: what gives the keyboard to the field of a panel just drawn selects its words.
  untrack(() => keeping.show(value()));
  const release = untrack(() => unsent.hold(keeping.send, keeping.holds));
  const stops = [on(field, "input", keeping.noted), on(field, "change", keeping.send), on(field, "blur", keeping.send)];
  // Each answer of the session gives the same name again: only another one is news.
  const about = $derived(options.of?.() ?? "");
  // Before the field is about something else: what was typed goes where it was typed for.
  $effect(() => {
    void about;
    return () => {
      keeping.send();
      keeping.awaits(null);
    };
  });
  $effect(() => {
    void about;
    keeping.show(value());
  });
  return () => {
    stops.forEach((stop) => stop());
    release();
  };
}
