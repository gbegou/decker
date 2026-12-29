// Naming something after `@`: the state of the list a page or a slide offers.
//
// The same in decker Write and decker Stage: `Pages.svelte` and the typing field of the
// canvas each hold one `Naming`, tell it what is typed, and draw it with `Offers.svelte`.
// What was typed is followed by the functions of completion.ts.

import type { Offer } from "../wire/Offer";
import { afterKey, afterTyping, nextChoice, typedLength, type Pending } from "./completion";

export class Naming {
  /** What was typed since the `@`; `null` when nothing is being named. */
  pending = $state.raw<Pending | null>(null);
  /** What the session offers for it. */
  offers = $state.raw<Offer[]>([]);
  /** The rank of the offer that Enter takes. */
  chosen = $state(0);
  /** Whether the session answered and had nothing: `Offers` says so, and what to do. */
  nothing = $state(false);
  /** Settles when the session has answered what fits; `null` when nothing is asked. */
  answering: Promise<void> | null = null;
  /** Whether a command typed the `@`, and not the person: it goes when nothing is chosen. */
  private asked = false;

  constructor(
    /** Asks the session what fits. */
    private ask: (typed: string) => Promise<Offer[]>,
    /** Puts an offer in the place of the `back` characters before the caret. */
    private put: (back: number, offer: Offer) => void,
    /** Takes that many characters away before the caret. */
    private erase: (back: number) => void,
  ) {}

  /** Starts as if `@` had been typed: what the Insert menu does. The caller types it. */
  begin(): void {
    this.typed("@");
    this.asked = true;
  }

  /** Follows characters typed in the text. */
  typed(text: string): void {
    this.follow(afterTyping(this.pending, text));
  }

  /** Follows a key that is not a character and that the text took. */
  pressed(key: string): void {
    this.follow(afterKey(this.pending, key));
  }

  /**
   * Ends the naming: a click elsewhere, Escape. What a command began leaves nothing in the text; an
   * `@` the person typed stays.
   */
  close(): void {
    if (this.pending !== null && this.asked) this.erase(typedLength(this.pending));
    this.follow(null);
  }

  /** Ends the naming when the text it was in is left: nothing more is asked of it. */
  forget(): void {
    this.follow(null);
  }

  /** Puts an offer in the text. */
  accept(offer: Offer): void {
    if (this.pending === null) return;
    this.put(typedLength(this.pending), offer);
    this.forget();
  }

  /**
   * Whether a key is for the list, which is still to come: Enter pressed right after "@smith" takes what the
   * list has, however late the session answers.
   */
  waits(key: string): boolean {
    const forList = ["Enter", "Tab", "ArrowDown", "ArrowUp"].includes(key);
    return forList && this.pending !== null && this.answering !== null && !this.pending.typed.endsWith(" ");
  }

  /**
   * Lets the list take a key when it has something to offer. Returns whether it did;
   * otherwise the key goes to the text as usual.
   */
  key(key: string): boolean {
    if (this.pending === null) return false;
    if (key === "Escape") {
      this.close();
      return true;
    }
    if (this.offers.length === 0) return false;
    // A space after the words keeps them as they are: Enter then starts a paragraph, and does not cite.
    if ((key === "Enter" || key === "Tab") && this.pending.typed.endsWith(" ")) {
      this.forget();
      return false;
    }
    if (key === "ArrowDown" || key === "ArrowUp") {
      this.chosen = nextChoice(this.chosen, key, this.offers.length);
    } else if (key === "Enter" || key === "Tab") {
      const offer = this.offers[this.chosen];
      if (offer) this.accept(offer);
    } else {
      return false;
    }
    return true;
  }

  /** Takes what is now typed, and asks what fits it. */
  private follow(pending: Pending | null): void {
    if (pending === null && this.pending === null) return;
    // Nothing had the first word: more words find nothing either.
    if (this.nothing && pending?.typed.endsWith(" ")) pending = null;
    this.pending = pending;
    if (pending === null) {
      this.answering = null;
      this.asked = false;
      this.offers = [];
      this.nothing = false;
      return;
    }
    this.answering = this.ask(pending.typed).then((found) => {
      // An answer that comes after more was typed is out of date.
      if (this.pending !== pending) return;
      this.answering = null;
      if (found.length === 0 && pending.typed.includes(" ")) return this.forget();
      this.offers = found;
      this.nothing = found.length === 0;
      this.chosen = 0;
    });
  }
}
