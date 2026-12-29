// Doing things in the order they were asked, though the session answers a moment later.
//
// A window does not know what a key did until the session says so. A command that looks at
// the selection right after a key (Shift+End, then the shortcut of a comment) would see the
// selection from before the key; Ctrl+Z right after a letter would find nothing to undo.
// So, when something was sent since the window last knew where things stand, a command asks
// first (`Call::Now`), and what is typed meanwhile waits behind it.
//
// What waits, waits as it was pressed. When the command is done, every key is pressed again, one
// after the other, on what has the keyboard by then: the box or the field the command opened, or
// the text when it opens none. When a command that was to open something could not, the keys were
// meant for what is not there, and are dropped: none of them goes in the text behind.

import { tick } from "svelte";
import type { Keyboard, KeyPress } from "../commands/keyboard";

/** How long what is typed waits for the field of something just put in, in milliseconds. */
export const FIELD_PATIENCE = 2000;

/** Something that waits for a command to be done. */
type Waiting =
  /** A key, pressed again when its turn comes. `at`: what had the keyboard; `left`: whether the person clicked since. */
  | { press: KeyPress; at: unknown; left?: boolean }
  /**
   * Something that was sent. `letters`: what it types (an accent, a letter an input method made); `always`:
   * done wherever the keyboard is by then: a change of a field, a command.
   */
  | { go: () => void; letters: string; always?: boolean };

/** What a command does with the keyboard. */
export interface How {
  /** Whether it need not know what was done before it. */
  atOnce?: boolean;
  /**
   * Whether what is typed after it is for what it opens: `true` for a box or a field; `"perhaps"` for a key that
   * takes the keyboard to a panel, or leaves it in the text (F4).
   */
  opens?: boolean | "perhaps";
}

/** The keyboard where there is no window. */
const NONE: Keyboard = { at: () => null, inText: () => true, awaitsField: () => false, type: () => {}, press: () => {}, hold: () => () => {} };

export class InOrder {
  /**
   * Whether something was sent since the window last knew where things stand. So it is at
   * first: a document that opens has a caret, which the window has not heard of yet.
   */
  private behind = true;
  /** Whether a command is waited for, or what it opens. */
  private busy = false;
  /** Whether what is waited for opens something: every key is for it, wherever it is pressed. */
  private opens = false;
  /** Whether the person clicked while a key was held: they say themselves where the next ones go. */
  private clicked = false;
  /** Whether the command is being done: what it sends goes at once. */
  private running = false;
  /** What waits, the first asked first. */
  private queue: Waiting[] = [];
  /** Counts the times what waits was given; 0 when it is not being given. An earlier time stops when another begins. */
  private giving = 0;
  private times = 0;
  /** Settles when the field that the command being done opens has the keyboard; `null` when it opens none. */
  private opening: Promise<unknown> | null = null;
  /** Lets the keys go to the window again; `null` while none is held. */
  private letGo: (() => void) | null = null;

  constructor(
    /** Sends what the fields hold back, asks the session where things stand and takes the answer in. */
    private catchUp: () => Promise<void>,
    private keyboard: Keyboard = NONE,
  ) {}

  /** Sends something that may change the selection or the content; `letters`: what it types. */
  send(go: () => void, letters = ""): void {
    // Letters that come from an input method while keys are given go after these.
    if (this.waits() || (letters !== "" && this.queue.length > 0 && !this.running)) {
      this.queue.push({ go: () => this.send(go, letters), letters });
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
    if (this.waits()) {
      this.queue.push({ go: () => this.change(go), letters: "", always: true });
      return;
    }
    this.behind = true;
    go();
  }

  /** Sends what belongs to a command that is waited for, after an answer it asked for itself. */
  part<Result>(go: () => Result): Result {
    const before = this.running;
    this.running = true;
    try {
      return go();
    } finally {
      this.running = before;
    }
  }

  /**
   * Has what is typed from now on wait until a field has opened: that of an equation just put in,
   * which the window shows only when the session has said what the equation is. In the text, the
   * letters meant for it would go under the equation. Or until a question shows, when there may be one to
   * ask: it gives `false` when nothing opens and what was typed goes nowhere (the file is closed), and
   * `"perhaps"` when it goes where the keyboard is.
   */
  until(opened: Promise<unknown>): void {
    if (this.running) {
      this.opening = opened;
      return;
    }
    if (this.busy) return;
    this.wait(true);
    void this.finish(this.keyboard.at(), opened, true);
  }

  /**
   * Does something that asks before it sends, such as a click that goes to a place: what is asked after it has its turn
   * after it. `work` sends through what it is given.
   */
  async inTurn(work: (send: (go: () => void) => void) => Promise<void>): Promise<void> {
    // Behind something else already, what it sends waits like the rest.
    if (this.busy || this.running) return work((go) => go());
    this.wait(false);
    const working = work((go) => this.part(go));
    void this.finish(this.keyboard.at(), working, false);
    return working;
  }

  /** Presses a key once something is known, and what is typed meanwhile after it. */
  after(known: Promise<unknown>, press: KeyPress): void {
    this.queue.unshift({ press, at: this.keyboard.at() });
    if (this.busy) return;
    this.wait(false);
    void this.finish(this.keyboard.at(), known, "perhaps");
  }

  /**
   * Runs a command once the window knows what was done before it: now, when it does, or when it need not know.
   * What it gives back counts: `false` when it could not be done, `true` when it opens something, whatever `how` says.
   */
  run(command: () => unknown, how: How = {}): void {
    if (this.waits()) {
      this.queue.push({ go: () => this.run(command, how), letters: "", always: how.opens !== undefined });
      if (how.opens) {
        this.opens = true;
        this.clicked = false;
      }
      return;
    }
    if (this.running) {
      command();
      return;
    }
    if (how.atOnce || !this.behind) {
      this.perform(command, how, false);
      return;
    }
    // Asked before anything waits: what a field held back goes with the question, ahead of it.
    const caughtUp = this.catchUp();
    this.wait(how.opens !== undefined);
    // An answer that does not come must not leave the keyboard dead: `finally` runs anyway.
    void caughtUp
      .catch(() => {})
      .finally(() => {
        this.behind = false;
        this.perform(command, how, true);
      });
  }

  /**
   * Does something once the window knows what was done before: now, when it does. It is never dropped: who
   * asks waits for it.
   */
  whenKnown(go: () => unknown): void {
    if (this.waits()) this.queue.push({ go: () => this.whenKnown(go), letters: "", always: true });
    else this.run(go);
  }

  /** Whether what is asked now has to wait. */
  private waits(): boolean {
    return this.busy && !this.running;
  }

  /** From now on, what is asked waits. The keys are held where they would go in the text, and everywhere when something opens. */
  private wait(opens: boolean): void {
    if (!this.busy) this.clicked = false;
    this.busy = true;
    this.opens = opens;
    const takes = (): boolean => {
      if (this.clicked || (this.busy && !this.opens && !this.queue.some((one) => "press" in one))) return this.keyboard.inText();
      return true;
    };
    const held = (press: KeyPress): void => void this.queue.push({ press, at: this.keyboard.at() });
    this.letGo ??= this.keyboard.hold(takes, held, () => {
      this.clicked = true;
      this.queue = this.queue.map((one) => ("press" in one ? { ...one, left: true } : one));
    });
  }

  /** Does a command; what was typed after it is given once what it opens has the keyboard. `waited`: whether it had to wait. */
  private perform(command: () => unknown, how: How, waited: boolean): void {
    const before = this.keyboard.at();
    let did: unknown = null;
    this.running = true;
    try {
      did = command();
    } finally {
      this.running = false;
      const opening = this.opening;
      this.opening = null;
      const refused = did === false && how.opens === true;
      const opens = refused ? false : did === true || opening !== null || how.opens || false;
      if (refused) this.drop();
      if (waited || opens) {
        this.wait(opens !== false);
        // A field the command opened has the keyboard once the window is drawn again. What
        // waited goes there at once: a timer would let the next key in before it.
        void this.finish(before, opening ?? tick(), opens);
      }
    }
  }

  /** Waits for what opens, then gives what waited. */
  private async finish(before: unknown, opened: Promise<unknown>, opens: boolean | "perhaps"): Promise<void> {
    const said = await opened.catch(() => {});
    if (said === false) this.drop();
    if (said === false || said === "perhaps") opens = said;
    // What takes the keyboard as it shows may do so one drawing later.
    await tick();
    if (opens === true && !(await this.moved(before))) this.drop();
    for (const end = Date.now() + FIELD_PATIENCE; opens && this.keyboard.awaitsField() && Date.now() < end; ) await moment();
    this.busy = false;
    this.opens = false;
    await this.give(before, opens === true);
  }

  /**
   * Waits until the keyboard has left where it was before a command that opens something. Gives `false` when it
   * stays in the text. In a field, it may be at the right place already: that of the find bar, when it is asked for again.
   */
  private async moved(before: unknown): Promise<boolean> {
    for (const end = Date.now() + FIELD_PATIENCE; Date.now() < end; await moment()) {
      const now = this.keyboard.at();
      if (now !== null && (now !== before || !this.keyboard.inText())) return true;
    }
    return !this.keyboard.inText();
  }

  /** Drops what was typed for what did not open. */
  private drop(): void {
    this.queue = this.queue.filter((one) => "go" in one && one.always);
  }

  /**
   * Gives what waited, one after the other. When the command took the keyboard elsewhere (it opened the field of a
   * comment), letters are typed there, and what was sent for the text, where it would replace what is selected, is not
   * done; the changes of the fields are. `opens`: whether something opened for these keys, wherever the person clicked
   * meanwhile. One of the keys may itself be a command that waits: the rest then goes on after it.
   */
  private async give(before: unknown, opens: boolean): Promise<void> {
    const time = ++this.times;
    this.giving = time;
    try {
      while (this.queue.length > 0 && !this.busy) {
        const next = this.queue.shift()!;
        const rest = this.queue;
        // What the key itself sends goes before the rest.
        this.queue = [];
        let done: void | Promise<void> = undefined;
        try {
          if ("press" in next) done = this.keyboard.press(next.press, next.left && !opens ? next.at : undefined);
          else if (next.always || this.keyboard.at() === before) next.go();
          else if (next.letters !== "") {
            let letters = next.letters;
            for (let one = rest[0]; one && "go" in one && !one.always && one.letters !== ""; one = rest[0]) letters += (rest.shift() as typeof one).letters;
            this.keyboard.type(letters);
          }
        } catch (error) {
          // It is told like any other, and what was typed after it is given all the same.
          queueMicrotask(() => {
            throw error;
          });
        }
        this.queue = [...this.queue, ...rest];
        if (!("press" in next)) continue;
        await done;
        // What the key does to the window is drawn before the next one: a box that closes, a list that is shorter.
        await tick();
        if (this.giving !== time) return;
      }
    } finally {
      if (this.giving === time && !this.busy) {
        this.giving = 0;
        this.letGo?.();
        this.letGo = null;
      }
    }
  }
}

/** A moment, for something that is still on its way. */
const moment = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 10));
