// "Something is wrong" in a window: the diagnostics, the debug mode, the recording of a
// problem, the notice after a failure. One for the four apps and all their windows.
//
// `startDiagnosis` is called once by each `main.ts`, before anything else shows. What it gives
// is also kept in `diagnosis()`, for the parts that show it (`parts/diagnosis`) and the
// commands of the Help menu (`commands.ts`).

import type { Backend } from "../backend/backend";
import type { DiagnosisCall } from "../wire/DiagnosisCall";
import type { DiagnosisState } from "../wire/DiagnosisState";
import type { Reply } from "../wire/Reply";
import { say } from "../words/words";
import { calls, watchBackend } from "./calls";
import { seen, watchInput } from "./input";
import { flush, logTo, messageOf, mode, note, report, watchPage } from "./lines";
import { aloneText, pageLines } from "./page";

/** How long the program has to answer before the window does without it, in milliseconds. */
const PATIENCE = 15_000;

/** What shows in the middle of the window. */
export type Box =
  /** The diagnostics, put on the clipboard. */
  | { type: "Text"; text: string; copied: boolean }
  /** The recording has ended: where to save it, with the pictures or not. */
  | { type: "Recorded"; pictures: number };

/** How things stand before the program has said. */
const UNKNOWN: DiagnosisState = { debug: false, text: false, log_file: null, recording: false, pictures: 0, unfinished: null };

export class Diagnosis {
  /** How the debug mode, the recording and the last run stand, as the program last said. */
  state = $state.raw<DiagnosisState>(UNKNOWN);
  /** The box open over the window, if one is. */
  box = $state.raw<Box | null>(null);
  /** Something to tell the person in passing: a file saved, a refusal. */
  notice = $state.raw<{ text: string; failed: boolean } | null>(null);
  /** Whether the panel of the debug mode shows. */
  overlay = $state(false);
  /** How many status bars show the debug mode: with none, the window gets a mark of its own. */
  bars = $state(0);
  /** Set while an audience sees this window: nothing shows of the diagnosis that was not just asked for. */
  hidden = $state(false);
  /** Whether something is being done that takes a while. */
  busy = $state(false);

  /** What the open document says of itself, set by the part that shows it. */
  private describe: () => string[] = () => [];

  constructor(
    private readonly backend: Backend,
    /** The name of this window in the log: `main`, `panel-notations`, `audience`. */
    readonly window: string,
  ) {}

  /** Asks the program how things stand. */
  async refresh(): Promise<void> {
    const reply = await this.ask({ type: "State" }).catch(() => null);
    if (reply) this.take(reply);
  }

  /** Has the open document described by a function, in the diagnostics; gives what stops it. */
  describing(describe: () => string[]): () => void {
    this.describe = describe;
    return () => {
      if (this.describe === describe) this.describe = () => [];
    };
  }

  /** What the open document says of itself now. */
  documentLines(): string[] {
    try {
      return this.describe();
    } catch (error) {
      return [`the document could not be described: ${messageOf(error)}`];
    }
  }

  /** "Copy diagnostics": puts them on the clipboard and shows them. */
  async copy(): Promise<void> {
    await this.working(async () => {
      const text = await this.text();
      const copied = await this.backend.copy(text).then(
        () => true,
        (error: unknown) => {
          report("diagnosis", `the clipboard refused the diagnostics: ${messageOf(error)}`);
          return false;
        },
      );
      this.box = { type: "Text", text, copied };
    });
  }

  /** The text of the diagnostics; what the window knows alone when the program does not answer. */
  private async text(): Promise<string> {
    const lines = pageLines(this.window, this.documentLines());
    try {
      await flush();
      const reply = await this.ask({ type: "Text", value: { page: lines.join("\n") } });
      if (reply.type === "Diagnosis" && reply.value.type === "Text") return reply.value.value;
      return aloneText(reply.type === "Failed" ? reply.value : reply.type, lines);
    } catch (error) {
      return aloneText(messageOf(error), lines);
    }
  }

  /** "Save a diagnostics file…": asks where, and writes the zip, with the pictures when agreed. */
  async save(pictures = false): Promise<void> {
    const day = new Date().toISOString().slice(0, 10);
    const path = await this.backend.chooseTarget(`decker-diagnostics-${day}.zip`, say("file.saveDiagnostics")).catch((error: unknown) => {
      this.tell(messageOf(error), true);
      return null;
    });
    if (!path) return;
    await this.working(async () => {
      await flush();
      const page = pageLines(this.window, this.documentLines()).join("\n");
      const reply = await this.ask({ type: "Save", value: { path, page, pictures } });
      if (reply.type === "Failed") return this.tell(reply.value, true);
      this.box = null;
      this.tell(say("diagnosis.saved", { path }), false);
    });
  }

  /** "Debug mode": switches it on or off, until switched again. */
  async setDebug(on: boolean): Promise<void> {
    await this.change({ type: "SetDebug", value: { on } });
  }

  /** "Record a problem": starts, or ends and asks where to save. */
  async record(): Promise<void> {
    const ending = this.state.recording;
    if (!ending) {
      await this.change({ type: "Record", value: { on: true } });
      return;
    }
    // The last key is followed to its end first (input.ts), so that the recording has it.
    await new Promise((resolve) => setTimeout(resolve, 100));
    await flush();
    await this.change({ type: "Record", value: { on: false } });
    if (!this.state.recording) this.box = { type: "Recorded", pictures: this.state.pictures };
  }

  /** Opens the web inspector of this window. */
  async inspect(): Promise<void> {
    await this.working(async () => {
      const reply = await this.ask({ type: "Inspect", value: { window: this.window } });
      if (reply.type === "Failed") this.tell(reply.value, true);
    });
  }

  /** The person has read that the last run did not end properly. */
  async acknowledge(): Promise<void> {
    this.state = { ...this.state, unfinished: null };
    await this.ask({ type: "Seen" }).catch(() => null);
  }

  /** Says something in passing. */
  private tell(text: string, failed: boolean): void {
    this.notice = { text, failed };
  }

  /** A call that changes how things stand. */
  private async change(call: DiagnosisCall): Promise<void> {
    await this.working(async () => {
      const reply = await this.ask(call);
      if (reply.type === "Failed") this.tell(reply.value, true);
      this.take(reply);
    });
  }

  /** Does something that asks the program; what goes wrong is told, never thrown. */
  private async working(work: () => Promise<void>): Promise<void> {
    this.busy = true;
    try {
      await work();
    } catch (error) {
      this.tell(say("call.failed", { reason: messageOf(error) }), true);
    } finally {
      this.busy = false;
    }
  }

  /** Asks the program, which has a while to answer: a program that hangs must not hang this too. */
  private async ask(call: DiagnosisCall): Promise<Reply> {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const late = new Promise<never>((_, refuse) => {
      timer = setTimeout(() => refuse(new Error(`no answer in ${PATIENCE / 1000} s`)), PATIENCE);
    });
    try {
      return await Promise.race([this.backend.call({ type: "Diagnosis", value: call }), late]);
    } finally {
      clearTimeout(timer);
    }
  }

  /** Takes in how things stand, when a reply says it. */
  private take(reply: Reply): void {
    if (reply.type !== "Diagnosis" || reply.value.type !== "State") return;
    const state = reply.value.value;
    const before = mode.debug;
    mode.debug = state.debug;
    mode.text = state.text;
    this.state = state;
    if (!state.debug) this.overlay = false;
    if (state.debug && !before) note("Info", "page", `debug mode: ${pageLines(this.window, this.documentLines()).join("; ")}`);
  }
}

/** The diagnosis of this window, once started. */
let current: Diagnosis | null = null;

/**
 * Starts the diagnosis of a window: its errors, its calls and its keys are watched from now on.
 * The first thing a window does with its backend.
 */
export function startDiagnosis(backend: Backend, name: string): Diagnosis {
  watchPage(window);
  watchInput(window);
  watchBackend(backend);
  logTo(backend, name);
  const started = new Diagnosis(backend, name);
  current = started;
  // For the smoke tests: the counts, to say why typing failed, and what "Copy diagnostics" says of the window.
  const page = () => pageLines(name, started.documentLines()).join("\n");
  Object.assign(window, { deckerSeen: seen, deckerCalls: calls, deckerPage: page });
  // Another window of decker may have switched the debug mode: looked at when the person comes back.
  window.addEventListener("focus", () => void started.refresh());
  void started.refresh();
  return started;
}

/** The diagnosis of this window; `null` where none was started (a part shown alone, a test). */
export function diagnosis(): Diagnosis | null {
  return current;
}
