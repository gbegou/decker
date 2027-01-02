// Slides and layouts taken from another presentation: what decker Stage asks the host, and
// what the window shows meanwhile (the slides to choose from, what did not come along).
//
// The parts are in parts/slides/Reuse.svelte; the commands in kit/apps/stage/src/reuseCommands.ts.

import type { Backend } from "../backend/backend";
import { CallFailed } from "../backend/backend";
import type { BroughtFormatting } from "../wire/BroughtFormatting";
import type { Call } from "../wire/Call";
import type { Carried } from "../wire/Carried";
import type { Reply } from "../wire/Reply";
import type { SlidesOverview } from "../wire/SlidesOverview";
import type { OpenPresentation } from "./open.svelte";
import { say } from "../words/words";
import { pictureWidth } from "./width";

/** About how wide a slide of the picker is, in pixels of the page (SlidePicker.svelte: 190 or a little more). */
const PICKED = 210;

/** Whether something did not come along, that the person should know of. */
export function incomplete(carried: Carried): boolean {
  return carried.missing.length + carried.notations.length + carried.definitions.length + carried.kept > 0;
}

/**
 * The slides chosen after a press on one in the picker: it is added or taken out; with Shift,
 * every slide from the one pressed before to it is added.
 */
export function chosenAfter(chosen: ReadonlySet<number>, rank: number, from: number | null): Set<number> {
  const after = new Set(chosen);
  if (from !== null) {
    for (let at = Math.min(from, rank); at <= Math.max(from, rank); at += 1) after.add(at);
  } else if (!after.delete(rank)) {
    after.add(rank);
  }
  return after;
}

/** Makes a new presentation with the layouts of another, or of a file of layouts. */
export async function createWithLayouts(backend: Backend, path: string, title: string, layouts: string): Promise<void> {
  const reply = await backend.call({ type: "CreateWithLayouts", value: { path, title, layouts, locale: "" } });
  if (reply.type === "Failed") throw new CallFailed(reply.value);
}

/** What a window of slides has under way with other presentations. */
export class Reuse {
  /** The other presentation being read; `null` when none is. A long one takes a moment. */
  reading: string | null = $state(null);
  /** The presentation whose slides are being chosen from, with its slides. */
  picker = $state.raw<{ path: string; overview: SlidesOverview } | null>(null);
  /** What did not come along the last time; `null` once the person has read it. */
  carried = $state.raw<Carried | null>(null);

  constructor(
    private readonly backend: Backend,
    private readonly presentation: OpenPresentation,
  ) {}

  /** Asks for another presentation and shows its slides to choose from. */
  async chooseSlides(): Promise<void> {
    const path = await this.other();
    if (!path) return;
    this.reading = path;
    const reply = await this.ask({ type: "SlidesOverview", value: { path, width: pictureWidth(PICKED) } });
    this.reading = null;
    if (reply?.type === "SlidesOverview") this.picker = { path, overview: reply.value };
  }

  /** Brings the slides chosen (by rank, in the order of their presentation), and closes the picker. */
  async bring(slides: number[], formatting: BroughtFormatting): Promise<void> {
    const path = this.picker?.path;
    this.picker = null;
    if (path === undefined || slides.length === 0) return;
    const sorted = [...slides].sort((one, other) => one - other);
    this.done(await this.ask({ type: "SlidesBring", value: { session: this.presentation.session, path, slides: sorted, formatting } }));
  }

  /** Asks for a file of layouts, or a presentation, and gives its layouts to this one. */
  async applyLayouts(): Promise<void> {
    const path = await this.other();
    if (!path) return;
    this.reading = path;
    const reply = await this.ask({ type: "LayoutsApply", value: { session: this.presentation.session, path } });
    this.reading = null;
    this.done(reply);
  }

  /** Asks where, and writes the layouts of this presentation as a file of layouts. Gives where. */
  async saveLayouts(): Promise<string | null> {
    const path = await this.backend.chooseTarget(`${this.presentation.name}.dkl`, say("file.saveLayouts"));
    if (!path) return null;
    this.presentation.flush();
    const reply = await this.ask({ type: "LayoutsSave", value: { session: this.presentation.session, path } });
    return reply ? path : null;
  }

  /** Asks for another presentation. */
  private async other(): Promise<string | null> {
    return (await this.backend.choosePresentation?.()) ?? null;
  }

  /** Notes what did not come along. */
  private done(reply: Reply | null): void {
    this.carried = reply?.type === "SlidesBrought" && incomplete(reply.value) ? reply.value : null;
  }

  /** Makes a call; when it fails the window says why, and `null` is given. */
  private async ask(call: Call): Promise<Reply | null> {
    // What was typed a moment ago is in the presentation before slides are put after it.
    this.presentation.flush();
    const reply = await this.backend.call(call);
    if (reply.type !== "Failed") return reply;
    this.presentation.refused = reply.value;
    return null;
  }
}
