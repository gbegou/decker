// The list of Pythons a person chooses from, like the interpreter list of VS Code: what it shows and what
// choosing a line does. The box is parts/macros/PythonPicker.svelte.
//
// The host finds the Pythons and says which can run macros; nothing is judged here.

import type { Backend } from "../backend/backend";
import type { Call } from "../wire/Call";
import type { Interpreter } from "../wire/Interpreter";
import type { PythonEntry } from "../wire/PythonEntry";
import type { PythonList } from "../wire/PythonList";
import type { Reply } from "../wire/Reply";
import type { SessionId } from "../wire/SessionId";
import { say, told } from "../words/words";

/** A line of the list. */
export interface Line {
  /** What tells it from the others. */
  key: string;
  name: string;
  /** Said on the right: where the Python comes from, that it is recommended. */
  aside: string;
  /** Said under the name: its path, or why it cannot be chosen. */
  detail: string;
  /** Whether macros run on it now. */
  used: boolean;
  /** Whether it can be chosen. */
  enabled: boolean;
  go: () => unknown;
}

/** `Python 3.12.4 (base)`: a Python as the list, the panel and the status bar name it. */
export function pythonName(python: Pick<PythonEntry, "name" | "version"> & { kind: PythonEntry["kind"] | null }): string {
  const version = python.version ?? "";
  if (python.kind === "Own") return say("python.own", { version }).trim();
  return `Python ${version}${python.name ? ` (${python.name})` : ""}`.replace("  ", " ").trim();
}

/** What the status bar says of the Python in use; `null` while it is not known. */
export function pythonInUse(interpreter: Interpreter | null): string | null {
  if (!interpreter) return null;
  return interpreter.problem ? say("python.missing") : pythonName(interpreter);
}

/** The name under which it is kept that the person does not want the notice. */
const LATER = "decker.python.later";

/** Whether the person answered **Not now** once. A storage that refuses to be read has no answer. */
function wasPutOff(): boolean {
  try {
    return localStorage.getItem(LATER) !== null;
  } catch {
    return false;
  }
}

/** Megabytes, as a person counts them: at least one. */
const megabytes = (bytes: number): number => Math.max(1, Math.round(bytes / 1e6));

/** Where a Python comes from, in a word. */
const from = (kind: PythonEntry["kind"]): string =>
  kind === "Own" ? say("python.recommended") : say(`python.${kind.toLowerCase() as "venv" | "conda" | "pyenv" | "system"}`);

/** The list of Pythons of one window. */
export class Pythons {
  /** Whether the box shows. */
  open = $state(false);
  /** Whether it asks for a path in place of the list. */
  typing = $state(false);
  /** What was found; `null` while it is looked for. */
  list = $state.raw<PythonList | null>(null);
  /** How many times the computer is being looked through now: the lines that go last wait for the end of it. */
  private searches = $state(0);
  /** The Python in use, and why not when there is none; `null` until something shows it. */
  used = $state<Interpreter | null>(null);
  /** Whether what is chosen is for this document alone. */
  forDocument = $state(false);
  /** How much of decker's own Python came, from 0 to 1; `null` when it is not on its way. */
  progress = $state<number | null>(null);
  /** Whether the host is trying what was chosen. */
  trying = $state(false);
  /** Why the last thing asked could not be done. */
  problem = $state<string | null>(null);
  /** The macro that waits for a Python to be chosen, as what runs it. */
  waiting = $state.raw<(() => unknown) | null>(null);
  /** Whether the person wants the list in place of the question asked when there is no Python. */
  choosing = $state(false);
  /** Whether something here needs a Python, so that the notice may say that there is none. */
  private needed = $state(false);
  /** Whether the person said **Not now** to the notice, here or another day. */
  private putOff = $state(wasPutOff());

  constructor(
    private backend: Backend,
    private session: SessionId,
  ) {}

  /** Opens the list; `then` is what waits for the choice. */
  show(then: (() => unknown) | null = null): void {
    this.waiting = then;
    this.choosing = false;
    this.typing = false;
    this.problem = null;
    this.forDocument = this.used?.for_document ?? false;
    this.open = true;
    this.searches += 1;
    void Promise.all([this.look(), this.find()]).finally(() => (this.searches -= 1));
  }

  /** Whether decker still looks for Pythons, for the list that is open. */
  get looking(): boolean {
    return this.searches > 0;
  }

  close(): void {
    this.open = false;
    this.waiting = null;
  }

  /** Whether the box is the question of a computer with no Python for macros, and not the list. */
  get asks(): boolean {
    if (!this.waiting || this.choosing) return false;
    return this.list ? this.list.pythons.every((python) => python.problem !== null) : (this.used?.problem ?? null) !== null;
  }

  /** The words of the button that gets decker's own; `null` when there is none to get. */
  get getting(): string | null {
    const offer = this.list?.offer;
    return offer && !offer.update ? say("python.get", { size: megabytes(offer.size) }) : null;
  }

  /** Whether the notice shows: macros are needed, no Python can run them, and the person did not put it off. */
  get notice(): boolean {
    return this.needed && !this.putOff && !this.open && this.progress === null && this.list !== null && (this.used?.problem ?? null) !== null;
  }

  /** Looks which Python runs macros, for something that needs one. When none does, the notice may say so. */
  async need(): Promise<void> {
    await this.find();
    if (!this.used?.problem) return;
    // Put off or not: the panel offers decker's own too, and the list says whether there is one to get.
    await this.look();
    this.needed = true;
  }

  /** Hides the notice for good. The status bar still says that there is no Python, and opens the list. */
  notNow(): void {
    this.putOff = true;
    try {
      localStorage.setItem(LATER, "1");
    } catch {
      // Nothing can be kept: the answer holds for this window only.
    }
  }

  /** Gets decker's own from the notice, for all documents. The status bar says how much came. */
  async getFromNotice(): Promise<void> {
    this.forDocument = false;
    await this.get(false);
  }

  /** Makes a call; what is refused is said in `problem`, and gives `null`. */
  private async ask(call: Call): Promise<Reply | null> {
    try {
      const reply = await this.backend.call(call);
      if (reply.type !== "Failed") return reply;
      this.problem = reply.value;
    } catch (error) {
      this.problem = error instanceof Error ? error.message : String(error);
    }
    return null;
  }

  /** Asks for the list. The one shown before stays until the new one is there. */
  private async look(): Promise<void> {
    const reply = await this.ask({ type: "MacroPythons", value: { session: this.session } });
    if (reply?.type === "MacroPythons") this.list = reply.value;
  }

  /** Asks which Python runs macros: for what shows it, the panel, the list and the status bar. */
  async find(): Promise<void> {
    const reply = await this.ask({ type: "MacroInterpreter", value: { session: this.session } });
    if (reply?.type === "MacroInterpreter") this.used = reply.value;
  }

  /** Runs macros on this Python from now on; `null` is the first that decker finds. */
  async choose(path: string | null): Promise<void> {
    this.problem = null;
    this.trying = true;
    const value = { path, session: this.session, for_document: this.forDocument };
    const done = await this.ask({ type: "SetMacroInterpreter", value });
    this.trying = false;
    if (!done) return;
    const { waiting } = this;
    this.close();
    await this.find();
    if (path !== null) await waiting?.();
  }

  /** Gets decker's own Python, or a newer one; one got for the first time is used at once. */
  async get(update: boolean): Promise<void> {
    if (this.progress !== null) return;
    this.problem = null;
    this.progress = 0;
    const reply = await this.ask({ type: "GetPython", value: { session: this.session } });
    // Given up meanwhile: the reason is known.
    if (this.progress === null) return void (this.problem = null);
    this.progress = null;
    if (reply?.type !== "Path") return;
    if (update) await Promise.all([this.look(), this.find()]);
    else await this.choose(reply.value);
  }

  /** Gives up getting it. */
  async giveUp(): Promise<void> {
    this.progress = null;
    await this.ask({ type: "StopPython" });
  }

  /** Hears how much came. What is said after the answer comes too late: there is nothing on its way any more. */
  hear(done: number, total: number): void {
    if (this.progress !== null && total > 0) this.progress = done / total;
  }

  /** Removes decker's own Python. */
  async remove(): Promise<void> {
    this.problem = null;
    if (await this.ask({ type: "RemovePython" })) await Promise.all([this.look(), this.find()]);
  }

  /** Lets the person find the program in a file box. */
  async browse(): Promise<void> {
    const path = await this.backend.choosePython?.();
    if (path) await this.choose(path);
  }

  /** Whether there is a file box to find one in. */
  get canBrowse(): boolean {
    return this.backend.choosePython !== undefined;
  }

  /**
   * The lines of the list. The first one stays first, and a line that comes while decker looks goes under those
   * there: none may move from under the mouse, or a click on **Enter path…** would start the download that took its
   * place. The commands that go after the Pythons come with the last of them.
   */
  lines(): Line[] {
    const { list, used } = this;
    const command = (key: string, name: string, go: () => unknown, aside = ""): Line => ({ key, name, aside, detail: "", used: false, enabled: true, go });
    const lines: Line[] = (list?.pythons ?? []).map((python) => ({
      key: python.path,
      name: pythonName(python),
      aside: from(python.kind),
      detail: python.problem ? told(python.problem) : python.path,
      used: python.path === used?.path,
      enabled: python.problem === null,
      go: () => this.choose(python.path),
    }));
    const offer = list?.offer;
    if (offer) {
      const holes = { size: megabytes(offer.size), version: offer.version };
      if (offer.update) lines.splice(1, 0, command("update", say("python.update", holes), () => this.get(true)));
      else lines.unshift(command("get", say("python.get", holes), () => this.get(false), say("python.recommended")));
    }
    lines.unshift(command("path", say("python.enter"), () => ((this.typing = true), (this.problem = null))));
    if (this.looking) return lines;
    if (used?.chosen) lines.push(command("automatic", say("macros.pythonAutomatic"), () => this.choose(null)));
    if (list?.removable) lines.push(command("remove", say("python.remove"), () => this.remove()));
    return lines;
  }
}
