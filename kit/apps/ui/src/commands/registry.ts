// The commands of an app, each described once.
//
// A command is something the person can ask for: "Bold", "Save". Toolbars, menus,
// keyboard shortcuts and the command palette all read this one list, so a command
// has the same name, the same help and the same shortcut wherever it shows.
//
// To add a command, see docs/dev/recipes.md ("A command of the interface").

import type { How } from "../document/order";
import type { Words } from "../words/en";
import { kindOf, say, told } from "../words/words";
import { shortcutOf, shownShortcut, type Pressed } from "./shortcut";

export interface Command {
  /**
   * Its name in the code, which is also where its words are: `bold` is shown as
   * `say("bold")` and explained by `say("bold.help")`.
   */
  id: CommandId;
  /** What it is about now, said after its name: the step that Undo would take back. */
  about?: () => string | null;
  /** Its keyboard shortcut, if it has one: "Mod+B". */
  shortcut?: string;
  /** A key without Control that does it, for its tooltip only: the letters of decker Talk. */
  key?: string;
  /** Other shortcuts that do it too, not shown: the keys another program gives to it. */
  also?: string[];
  /** Does it. */
  run: () => void;
  /** Does it when the person found it in the palette by another word for it, "margins": goes to what the word names. */
  runFor?: (word: string) => void;
  /**
   * What it does at once, before a shortcut waits for what was typed before it:
   * a command that opens a text gives it the keyboard here, so that no letter is lost.
   */
  before?: () => void;
  /**
   * Whether its shortcut does not wait for what was typed before it: the command looks neither at the
   * selection nor at the content. The find bar has the keyboard at once, so every key pressed next is its own.
   * The palette too, which asks itself what can be done (`whenKnown`).
   */
  atOnce?: boolean;
  /**
   * Whether it opens a box or a field: every key pressed after its shortcut is for that, and goes there once it is open;
   * when it cannot open, those keys are dropped. Without it the keys go where the keyboard is when the command is
   * done, which may be before a box has shown. A command with a shortcut whose name ends with "…" has it, or a test fails
   * (`opens.test.ts`). `"perhaps"`: a key that takes the keyboard to a panel, or leaves it in the text (F4).
   * A command that knows only later whether it opens something says so itself, with `InOrder.until` (F7, Ctrl+W).
   */
  opens?: How["opens"] | (() => How["opens"]);
  /** Whether it can be done now (default: yes). A button is grayed otherwise. */
  enabled?: () => boolean;
  /** Whether it is "on" now, for commands that switch something (bold). */
  active?: () => boolean;
  /**
   * Whether its shortcut also works while the keyboard is in a field of a panel or in
   * the source editor (save, zoom). The others (bold, undo, select all) are left to
   * the field there, which has its own meaning for those keys.
   */
  everywhere?: boolean;
}

/** What a command opens, asked now. */
export const opensOf = (command: Command | null): How["opens"] => (typeof command?.opens === "function" ? command.opens() : command?.opens);

/** The ids commands can have: the names in the words table that have a `.help`. */
export type CommandId = {
  [Name in keyof Words]: `${Name}.help` extends keyof Words ? Name : never;
}[keyof Words];

/** What keeps the commands behind what was typed before them (`document/order.ts`). */
interface Order {
  run(command: () => unknown, how?: How): void;
  whenKnown?(go: () => unknown): void;
}

export class Registry {
  private commands = new Map<CommandId, Command>();

  /**
   * `order` runs a command once what was typed before it is known to be done (see
   * `document/order.ts`); without it, a command runs at once.
   */
  constructor(private order: Order = { run: (command) => command() }) {}

  /** Adds commands. A command added twice replaces the first. */
  add(...commands: Command[]): void {
    for (const command of commands) this.commands.set(command.id, command);
  }

  /** The command with an id. Throws when there is none: that is a mistake in the code. */
  get(id: CommandId): Command {
    const command = this.commands.get(id);
    if (!command) throw new Error(`no command is called ${id}`);
    return command;
  }

  /**
   * Runs a command chosen in a menu, on a button or in the palette, there maybe by another `word` for it. Tells whether
   * it opens something.
   */
  choose(id: CommandId, word?: string): boolean {
    const command = this.get(id);
    command.before?.();
    if (word !== undefined && command.runFor) command.runFor(word);
    else command.run();
    return opensOf(command) === true;
  }

  /** Does something once what was typed before is known, and with it what can be done: now, without an order to keep. */
  whenKnown(go: () => unknown): void {
    if (this.order.whenKnown) this.order.whenKnown(go);
    else go();
  }

  /** Every command, in the order they were added. */
  all(): Command[] {
    return [...this.commands.values()];
  }

  /** The name of a command, for a button or a menu. */
  name(id: CommandId): string {
    const what = this.commands.get(id)?.about?.();
    return what ? say("command.about", { name: say(id), what: told(what) }) : say(id);
  }

  /**
   * What a command does, when its name does not tell enough ("Draft", "Freeze"); `undefined`
   * for the others, which need no explanation.
   */
  explanation(id: CommandId): string | undefined {
    const help = `${id}.help` as keyof Words;
    return kindOf(help) === "explain" ? say(help) : undefined;
  }

  /** The tooltip of its button: "Bold (Ctrl+B)", then its explanation if it has one. */
  tip(id: CommandId, mac: boolean): string {
    const { shortcut, key } = this.get(id);
    const keys = shortcut ? shownShortcut(shortcut, mac) : key;
    const first = keys ? `${this.name(id)} (${keys})` : this.name(id);
    return [first, this.explanation(id)].filter(Boolean).join("\n");
  }

  /**
   * Runs the command a key press asks for, if any. Returns whether there was one,
   * so that the caller can stop the browser from doing its own thing with the key.
   * `inField` says the keyboard is in a field of a panel or in the source editor:
   * only the commands marked `everywhere` run then. `among` keeps to a few commands.
   */
  press(pressed: Pressed, mac: boolean, inField = false, among?: readonly CommandId[]): boolean {
    const shortcut = shortcutOf(pressed, mac);
    if (!shortcut) return false;
    const command = this.all().find((candidate) => candidate.shortcut === shortcut || candidate.also?.includes(shortcut));
    if (!command || among?.includes(command.id) === false || (inField && !command.everywhere)) return false;
    // Whether it can be done is asked then too: a letter typed just now can be undone.
    if (command.enabled?.() !== false) command.before?.();
    this.order.run(
      () => {
        if (command.enabled?.() === false) return false;
        command.run();
      },
      { atOnce: command.atOnce, opens: opensOf(command) },
    );
    return true;
  }
}
