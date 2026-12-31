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
import type { MacroAnswer } from "../wire/MacroAnswer";
import type { MacroConsent } from "../wire/MacroConsent";
import type { MacroEnd } from "../wire/MacroEnd";
import type { MacroEntry } from "../wire/MacroEntry";
import type { MacroEvent } from "../wire/MacroEvent";
import type { MacroForm } from "../wire/MacroForm";
import type { MacroList } from "../wire/MacroList";
import type { MacroPath } from "../wire/MacroPath";
import type { MacroScope } from "../wire/MacroScope";
import type { SessionId } from "../wire/SessionId";
import type { MenuEntry } from "../parts/Menus.svelte";
import type { Place } from "../commands/search";
import { onMac, shortcutOf, shownShortcut, type Pressed } from "../commands/shortcut";
import { shownLanguage } from "../words/language.svelte";
import { say } from "../words/words";
import { inLanguage, macroOf, templatesOf, used } from "./extensions";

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
  /** What the macro that runs asks the person, `null` when it asks nothing. */
  asking = $state.raw<MacroForm | null>(null);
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

  /** An entry of a menu that runs a macro. */
  private entry(macro: MacroEntry): MenuEntry {
    const { name, description } = inLanguage(macro);
    return {
      name,
      help: description,
      note: { Person: say("macros.person"), Document: say("macros.document"), Extension: macro.key ? shownShortcut(macro.key, onMac()) : undefined }[macro.scope],
      enabled: !this.busy && !this.held,
      run: () => void this.run(macro.path),
    };
  }

  /** The entries of the Macros menu: one for each macro found, then a submenu for each extension that has some. */
  entries(): MenuEntry[] {
    const submenus = used(this.list?.extensions ?? []).filter((one) => one.macros.length > 0).map((one) => {
      const { name, description } = inLanguage(one);
      return { name, help: description, entries: one.macros.map((macro) => this.entry(macro)) };
    });
    return [...(this.list?.macros ?? []).map((macro) => this.entry(macro)), ...submenus];
  }

  /** The macros for the command palette, each with the name of its menu. */
  places(): Place[] {
    if (this.busy || this.held) return [];
    const place = (macro: MacroEntry, note: string): Place => ({ key: macro.path, name: inLanguage(macro).name, note, go: () => void this.run(macro.path) });
    const extensions = used(this.list?.extensions ?? []).flatMap((one) => one.macros.map((macro) => place(macro, inLanguage(one).name)));
    return [...(this.list?.macros ?? []).map((macro) => place(macro, say("menu.macros"))), ...extensions];
  }

  /** The submenu of the documents to start from that extensions offer; `null` when they offer none. */
  templates(create: (template: string) => void): MenuEntry | null {
    const entries = templatesOf(this.list?.extensions ?? []).map((one) => {
      const { name, description } = inLanguage(one);
      return { name, help: description, run: () => create(one.id) };
    });
    return entries.length > 0 ? { name: say("extensions.newFrom"), entries } : null;
  }

  /** Runs the macro whose extension gave it the keys pressed; tells whether there is one. The app's own keys are asked before. */
  press(pressed: Pressed, inField: boolean): boolean {
    const shortcut = inField ? null : shortcutOf(pressed, onMac());
    const macro = shortcut ? macroOf(this.list?.extensions ?? [], shortcut) : undefined;
    if (!macro || this.busy || this.held) return false;
    void this.run(macro.path);
    return true;
  }

  /** Turns an extension on or off, for every program of decker. */
  async setExtension(id: string, on: boolean): Promise<void> {
    const reply = await this.act(() => this.backend.call({ type: "SetExtension", value: { id, on } }));
    if (reply?.type === "Done") await this.refresh();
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
    } else if (event.type === "Asks") {
      this.asking = event.value;
      this.panel = true;
    } else {
      this.asking = null;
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
      // For a window that opens while a macro waits. Else the pushes say it, and this list may be older than them.
      this.asking ??= list.value.asking;
    }
  }

  /** Asks the host which Python runs the macros: for the panel, which is what shows it. */
  async findPython(): Promise<void> {
    const python = await this.ask(() => this.backend.call({ type: "MacroInterpreter", value: { session: this.session } }));
    if (python?.type === "MacroInterpreter") this.interpreter = python.value;
  }

  /** Runs a macro; a first run of one that came with the document, or in an extension the person added, asks for consent first. */
  async run(path: string, consent = false): Promise<void> {
    const reply = await this.act(() =>
      this.backend.call({ type: "RunMacro", value: { session: this.session, path, consent, language: shownLanguage() } }),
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

  /** Copies a macro of an extension to the person's folder, for them to change, and lists it. */
  async copy(path: string): Promise<void> {
    const reply = await this.act(() => this.backend.call({ type: "CopyMacro", value: { session: this.session, path } }));
    // Asking for the list again would clear the reason of a refusal.
    if (reply?.type === "Path") await this.refresh();
  }

  /** Gives the macro what the person answered; `null` when they gave up, which ends it. */
  async answer(answers: MacroAnswer[] | null): Promise<void> {
    this.asking = null;
    await this.act(() => this.backend.call({ type: "AnswerMacro", value: { session: this.session, answers } }));
  }

  /** Asks the person for the path a macro wants, as the app asks for its own files. */
  choosePath(of: MacroPath): Promise<string | null> {
    if (of === "Folder") return this.backend.chooseFolder();
    return of === "NewDocument" ? this.backend.chooseNewDocument() : this.backend.chooseDocument();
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
