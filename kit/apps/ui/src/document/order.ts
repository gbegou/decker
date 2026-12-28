// Doing things in the order they were asked, though the session answers a moment later.
//
// A window does not know what a key did until the session says so. A command that looks at
// the selection right after a key (Shift+End, then the shortcut of a comment) would see the
// selection from before the key; Ctrl+Z right after a letter would find nothing to undo.
// So, when something was sent since the window last knew where things stand, a command asks
// first (`Call::Now`), and what is typed meanwhile waits behind it.

import { tick } from "svelte";

/** How long what is typed waits for the field of something just put in, in milliseconds. */
export const FIELD_PATIENCE = 2000;

/** Something typed or pressed that waits for a command to be done. */
interface Held {
  /** Does it as it would have been done. */
  go: () => void;
  /** The letters it types, if it types some. */
  letters: string;
  /** Whether it is done wherever the keyboard is by then: a change of a field, and no key. */
  always?: boolean;
}

export class InOrder {
  /**
   * Whether something was sent since the window last knew where things stand. So it is at
   * first: a document that opens has a caret, which the window has not heard of yet.
   */
  private behind = true;
  /** What waits for the command to be done; `null` when none is waited for. */
  private held: Held[] | null = null;
  /** Whether the command is being done: what it sends goes at once. */
  private running = false;
  /** Settles when the field that the command being done opens has the keyboard; `null` when it opens none. */
  private opening: Promise<unknown> | null = null;

  constructor(
    /** Sends what the fields hold back, asks the session where things stand and takes the answer in. */
    private catchUp: () => Promise<void>,
    /** Which field has the keyboard. */
    private keyboard: () => unknown = () => (typeof document === "undefined" ? null : document.activeElement),
    /** Types letters in the field that has the keyboard. */
    private typeHere: (letters: string) => void = (letters) => void document.execCommand("insertText", false, letters),
  ) {}

  /** Sends something that may change the selection or the content; `letters`: what it types. */
  send(go: () => void, letters = ""): void {
    if (this.held && !this.running) {
      this.held.push({ go: () => this.send(go, letters), letters });
      return;
    }
    this.behind = true;
    go();
  }

  /**
   * Sends a change that names what it changes: what was written in a field, a button of a panel.
   * It waits like the rest, but is never dropped: a field sends what it has as the keyboard
   * leaves it, which is just when a command takes the keyboard elsewhere.
   */
  change(go: () => void): void {
    if (this.held && !this.running) {
      this.held.push({ go: () => this.change(go), letters: "", always: true });
      return;
    }
    this.behind = true;
    go();
  }

  /**
   * Has what is typed from now on wait until a field has opened: that of an equation just put in,
   * which the window shows only when the session has said what the equation is. In the text, the
   * letters meant for it would go under the equation.
   */
  until(opened: Promise<unknown>): void {
    if (this.running) {
      this.opening = opened;
      return;
    }
    if (this.held) return;
    this.held = [];
    const before = this.keyboard();
    void opened.catch(() => {}).finally(() => this.release(before));
  }

  /**
   * Runs a command once the window knows what was done before it: now, when it does. One that need not
   * know (`atOnce`) runs now too, unless another command is waited for: it then has its turn after it.
   */
  run(command: () => void, atOnce = false): void {
    if (this.held && !this.running) {
      // From here on, one that runs at once is like the others: the letters typed after it are for what it opens.
      this.held.push({ go: () => this.run(command), letters: "" });
      return;
    }
    if (atOnce || !this.behind || this.running) {
      command();
      return;
    }
    // Asked before anything is held: what a field held back goes with the question, ahead of it.
    const caughtUp = this.catchUp();
    this.held = [];
    // An answer that does not come must not leave the keyboard dead: `finally` runs anyway.
    void caughtUp
      .catch(() => {})
      .finally(() => {
        const before = this.keyboard();
        this.behind = false;
        this.running = true;
        try {
          command();
        } finally {
          this.running = false;
          // A field the command opened has the keyboard once the window is drawn again. What
          // waited goes there at once: a timer would let the next key in before it.
          const opened = this.opening ?? tick();
          this.opening = null;
          void opened.catch(() => {}).then(() => this.release(before));
        }
      });
  }

  /**
   * Does something once the window knows what was done before: now, when it does. What is typed meanwhile in
   * the text waits behind it, as for a command, but it is never dropped: who asks waits for it.
   */
  whenKnown(go: () => void): void {
    if (this.held && !this.running) this.held.push({ go: () => this.whenKnown(go), letters: "", always: true });
    else this.run(go);
  }

  /**
   * Lets go what waited. When the command took the keyboard elsewhere (it opened the field
   * of a comment), the letters typed meanwhile were meant for there: in the text, they
   * would replace what is selected. The keys are dropped, the changes of the fields are done.
   */
  private release(before: unknown): void {
    const waiting = this.held ?? [];
    this.held = null;
    if (this.keyboard() === before) {
      waiting.forEach((one) => one.go());
      return;
    }
    waiting.filter((one) => one.always).forEach((one) => one.go());
    const letters = waiting.map((one) => one.letters).join("");
    if (letters !== "") this.typeHere(letters);
  }
}
