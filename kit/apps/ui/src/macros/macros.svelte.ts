// What a window knows about macros: the list of them, the interpreter, and the run in
// progress with what it printed and how it ended.
//
// The host does all the work (see kit/crates/decker-host/src/macros); this class only
// asks, listens to the pushes of the session and keeps what the panel shows. While a
// macro runs the host refuses edits, so `busy` is what the window uses to show the
// "macro running" state and to make the pages read-only.

import type { Backend } from "../backend/backend";
import { CallFailed } from "../backend/backend";
import type { Interpreter } from "../wire/Interpreter";
import type { MacroConsent } from "../wire/MacroConsent";
import type { MacroEnd } from "../wire/MacroEnd";
import type { MacroEvent } from "../wire/MacroEvent";
import type { MacroList } from "../wire/MacroList";
import type { MacroScope } from "../wire/MacroScope";
import type { SessionId } from "../wire/SessionId";
import { say } from "../words/words";

/** One printed line of a macro: ordinary output, or what it wrote as an error. */
export interface Printed {
  error: boolean;
  text: string;
}

/** The macros of one open document or presentation. */
export class Macros {
  /** What the host lists: person's and document's macros, the examples. */
  list = $state<MacroList | null>(null);
  /** The Python decker would use, and why not when it would not; `null` until the panel asked. */
  interpreter = $state<Interpreter | null>(null);
  /** The name of the macro that runs now, `null` when none does. */
  running = $state<string | null>(null);
  /** What the current or last run printed. */
  output = $state<Printed[]>([]);
  /** How the last run ended, `null` while one runs or before any. */
  end = $state<MacroEnd | null>(null);
  /** A macro from the document's folder that waits for the person's first consent. */
  consent = $state<MacroConsent | null>(null);
  /** Why the last thing asked could not be done. */
  problem = $state<string | null>(null);
  /** Whether the panel with the list and the output shows. */
  panel = $state(false);
  /** Whether the document is out of sight, behind a comparison: no macro may change it then. */
  held = $state(false);
  /** Whether the box that asks the name of a new macro shows. */
  making = $state(false);

  constructor(
    private backend: Backend,
    private session: SessionId,
  ) {}

  /** Whether a macro is running: the window must not offer edits then. */
  get busy(): boolean {
    return this.running !== null;
  }

  /** The entries of the Macros menu that list the macros found: one per macro, to run it. */
  entries(): { name: string; help: string; note: string; enabled: boolean; run: () => void }[] {
    return (this.list?.macros ?? []).map((macro) => ({
      name: macro.name,
      help: macro.description,
      note: macro.scope === "Person" ? say("macros.person") : say("macros.document"),
      enabled: !this.busy && !this.held,
      run: () => void this.run(macro.path),
    }));
  }

  /** Starts hearing the pushes of the session; gives the function that stops it. */
  listen(): () => void {
    return this.backend.listen((push) => {
      if (push.session === this.session && push.event.type === "Macro") this.receive(push.event.value);
    });
  }

  /** Takes what a push says about a macro; called for every push of the session. */
  receive(event: MacroEvent): void {
    if (event.type === "Started") {
      this.running = event.value.name;
      this.output = [];
      this.end = null;
      this.panel = true;
    } else if (event.type === "Output") {
      this.output = [...this.output, event.value];
    } else {
      this.running = null;
      this.end = event.value;
      if (event.value.outcome !== "Done") this.panel = true;
      void this.refresh();
    }
  }

  /** Opens the box that asks the name of a new macro, over the panel that will list it. */
  startMaking(): void {
    this.problem = null;
    this.panel = true;
    this.making = true;
  }

  /** Does what the person asked from a menu or the panel; when it is refused, the panel opens and says why. */
  private async act<T>(work: () => Promise<T>): Promise<T | null> {
    const result = await this.ask(work);
    if (this.problem !== null) this.panel = true;
    return result;
  }

  /** Runs a call; says in `problem` what the host refuses instead of throwing. */
  private async ask<T>(work: () => Promise<T>): Promise<T | null> {
    try {
      this.problem = null;
      const result = await work();
      const reply = result as { type?: string; value?: unknown } | null;
      if (reply?.type === "Failed") this.problem = String(reply.value);
      return result;
    } catch (error) {
      this.problem = error instanceof CallFailed || error instanceof Error ? error.message : String(error);
      return null;
    }
  }

  /**
   * Asks the host again for the list of macros: when the document opens, when the menu does.
   * Python is not looked for here: that starts it, which is slow (see `findPython`).
   */
  async refresh(): Promise<void> {
    const list = await this.ask(() => this.backend.call({ type: "MacroList", value: { session: this.session } }));
    if (list?.type === "MacroList") {
      this.list = list.value;
      this.running = list.value.running;
    }
  }

  /** Asks the host which Python runs the macros: for the panel, which is what shows it. */
  async findPython(): Promise<void> {
    const python = await this.ask(() => this.backend.call({ type: "MacroInterpreter", value: { session: this.session } }));
    if (python?.type === "MacroInterpreter") this.interpreter = python.value;
  }

  /** Runs a macro; a first run of one from the document's folder asks for consent first. */
  async run(path: string, consent = false): Promise<void> {
    const reply = await this.act(() =>
      this.backend.call({ type: "RunMacro", value: { session: this.session, path, consent } }),
    );
    if (reply?.type === "MacroNeedsConsent") this.consent = reply.value;
    else this.consent = null;
  }

  /** The person has read the consent text and agrees: runs the macro for good. */
  async allow(): Promise<void> {
    const waiting = this.consent;
    this.consent = null;
    if (waiting) await this.run(waiting.path, true);
  }

  /** Stops the running macro; the host restores the document. */
  async stop(): Promise<void> {
    await this.act(() => this.backend.call({ type: "StopMacro", value: { session: this.session } }));
  }

  /**
   * Makes a macro file, from an example or the commented starter, and lists it. Gives whether it
   * was made; when it was not (the name is taken), the box stays open and says why.
   */
  async make(name: string, scope: MacroScope, from: string | null): Promise<boolean> {
    await this.ask(() => this.backend.call({ type: "NewMacro", value: { session: this.session, name, scope, from } }));
    // Asking for the list again would clear the reason.
    if (this.problem !== null) return false;
    this.making = false;
    await this.refresh();
    return true;
  }

  /** Shows a macros folder in the file manager of the system. */
  async openFolder(scope: MacroScope): Promise<void> {
    await this.act(() => this.backend.call({ type: "OpenMacroFolder", value: { session: this.session, scope } }));
  }

  /** Chooses the interpreter (`null` goes back to finding one by itself). */
  async choose(path: string | null): Promise<void> {
    await this.ask(() => this.backend.call({ type: "SetMacroInterpreter", value: { path } }));
    const refused = this.problem;
    await this.refresh();
    await this.findPython();
    this.problem ??= refused;
  }
}
