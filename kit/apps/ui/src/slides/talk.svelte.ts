// The presenter's side of decker Talk: which moment is shown, what covers the audience's
// screen (black, white), whether it is frozen, where the speaker points or draws, the
// digits of a slide being typed, the timer.
//
// The logic is in plain functions with tests (`present.ts`, `timer.ts`, `talk/ink.ts`); this
// class only keeps the state between them, as `$state` the components draw, and tells the
// host what the audience is to see (`TalkShow`) and what is drawn (`TalkInk`): the audience's
// window follows the same session and shows what the host pushes (`talk/following.svelte.ts`).
//
// What is presented is a `Deck` (talk/deck.ts): a decker presentation or a PDF.

import type { Backend } from "../backend/backend";
import { messageOf } from "../diagnosis/lines";
import type { Deck } from "../talk/deck";
import { applied, HIGHLIGHTER_COLORS, HIGHLIGHTER_WIDTH, PEN_COLORS, PEN_WIDTHS, placeKey, type InkBook } from "../talk/ink";
import type { Call } from "../wire/Call";
import type { Cover } from "../wire/Cover";
import type { InkEdit } from "../wire/InkEdit";
import type { InkPlace } from "../wire/InkPlace";
import type { InkPoint } from "../wire/InkPoint";
import type { InkStroke } from "../wire/InkStroke";
import type { Pointer } from "../wire/Pointer";
import type { Presenting } from "../wire/Presenting";
import type { SlideId } from "../wire/SlideId";
import { say } from "../words/words";
import { jumpNumber, nextMoment, placeOf, rankOfNumber, startAt, stepped, talkKey, type Moment, type Place } from "./present";
import { shownPointer } from "./pointer";
import { paused, RESET, started, type Timer } from "./timer";

/** What a speaker can ask by a key or a button. */
export type TalkMove = "next" | "previous" | "first" | "last";

/** What the mouse, the stylus or a finger does on the slide of the presenter's view. */
export type TalkTool = "none" | "laser" | "pen" | "highlighter" | "eraser";

export class Talk {
  /** The rank of the moment shown among the moments. */
  rank = $state(0);
  /** What covers the audience's screen: nothing, black or white. */
  cover = $state<Cover>("Nothing");
  /** The moment the audience keeps seeing while the presenter looks elsewhere (F); `null` when not frozen. */
  frozen = $state<Moment | null>(null);
  /** The rank to go back to ("where I was"), set by a jump; `null` before any. */
  before = $state<number | null>(null);
  /** The tool of the mouse on the slide. */
  tool = $state<TalkTool>("none");
  /** The colour of the pen, and its width in ten-thousandths of the slide's width. */
  penColor = $state<string>(PEN_COLORS[0]);
  penWidth = $state<number>(PEN_WIDTHS[1]);
  /** The colour of the highlighter. */
  highlighterColor = $state<string>(HIGHLIGHTER_COLORS[0]);
  /** Whether the pointer's key (L) is held: the pointer shows while it is. */
  holding = $state(false);
  /** Where the speaker points on the slide of the presenter's view; `null` off it. */
  pointer = $state<Pointer | null>(null);
  /** The strokes drawn, by place. */
  ink = $state.raw<InkBook>(new Map());
  /** The digits of a slide's number typed so far, before Enter. */
  digits = $state("");
  /** The timer of the talk. */
  timer = $state<Timer>(RESET);
  /** Why the last thing told to the host did not get through; `null` when it did. */
  refused = $state<string | null>(null);

  /** What is presented. */
  readonly deck: Deck;

  /** The last moment told to the host, so that the same is not told twice. */
  private told = "";
  /** The points drawn since the host was last told, sent together once a frame. */
  private pending: InkPoint[] = [];
  /** The place of the stroke being drawn, while one is. */
  private drawing: string | null = null;

  constructor(
    private backend: Backend,
    deck: Deck,
  ) {
    this.deck = deck;
  }

  /** Every moment of the talk. */
  get moments(): Moment[] {
    return this.deck.moments;
  }

  /** The moment shown; `null` while the deck has not come, or has nothing to present. */
  get moment(): Moment | null {
    return this.moments[Math.min(this.rank, this.moments.length - 1)] ?? null;
  }

  /** What the audience sees: the moment frozen, or the moment shown. */
  get audience(): Moment | null {
    return this.frozen ?? this.moment;
  }

  /** The moment that comes next: the next click, or the next slide. */
  get next(): Moment | null {
    return nextMoment(this.moments, Math.min(this.rank, this.moments.length - 1));
  }

  /** Where the moment shown is. */
  get place(): Place | null {
    return placeOf(this.moments, Math.min(this.rank, this.moments.length - 1));
  }

  /** Goes on, back, or to an end. A jump to an end can be gone back from. */
  go(move: TalkMove): void {
    if (move === "first" || move === "last") this.leap(stepped(this.rank, move, this.moments.length));
    else this.rank = stepped(this.rank, move, this.moments.length);
  }

  /** Goes to a rank by a jump, keeping where the talk was to go back to it. */
  private leap(rank: number): void {
    if (rank !== this.rank) this.before = this.rank;
    this.rank = rank;
  }

  /** Goes back to where the talk was before the last jump (and the jump can be gone back to). */
  goBack(): void {
    if (this.before === null) return;
    const here = this.rank;
    this.rank = Math.min(this.before, Math.max(this.moments.length - 1, 0));
    this.before = here;
  }

  /** Shows the slide of a number (from 1), as it first appears. Gives whether there is one. */
  jump(number: number): boolean {
    const rank = rankOfNumber(this.moments, number);
    if (rank !== null) this.leap(rank);
    return rank !== null;
  }

  /** Shows a slide as it first appears (a slide not in the talk is not presented: nothing happens). */
  show(slide: SlideId): void {
    if (this.moments.some((moment) => moment.slide === slide)) this.leap(startAt(this.moments, slide));
  }

  /** Covers the audience's screen with black or white, or takes that cover off. */
  toggleCover(cover: "Black" | "White"): void {
    this.cover = this.cover === cover ? "Nothing" : cover;
  }

  /** Blacks the audience's screen, or brings the slide back. */
  toggleBlack(): void {
    this.toggleCover("Black");
  }

  /** Freezes what the audience sees on the moment shown now, or lets it follow again. */
  toggleFreeze(): void {
    this.frozen = this.frozen ? null : this.moment;
  }

  /** Takes a tool, or puts it down when it is the one in hand. */
  toggleTool(tool: Exclude<TalkTool, "none">): void {
    this.tool = this.tool === tool ? "none" : tool;
    this.endStroke();
  }

  /** Turns the pointer on, or off (the laser among the tools). */
  togglePointer(): void {
    this.toggleTool("laser");
  }

  /** Whether the audience sees the pointer: the laser in hand, or its key held. */
  get pointing(): boolean {
    return this.tool === "laser" || this.holding;
  }

  /** The pointer the audience sees; `null` when it is off or off the slide. */
  get shownPointer(): Pointer | null {
    return shownPointer(this.pointer, this.pointing);
  }

  /** The strokes on the moment shown to the presenter. */
  get strokes(): readonly InkStroke[] {
    const moment = this.moment;
    return moment ? (this.ink.get(placeKey(this.deck.place(moment))) ?? []) : [];
  }

  /** The strokes on what the audience sees. */
  get audienceStrokes(): readonly InkStroke[] {
    const moment = this.audience;
    return moment ? (this.ink.get(placeKey(this.deck.place(moment))) ?? []) : [];
  }

  /** Changes the ink of the moment shown, here and for the host. */
  private edit(edit: InkEdit): void {
    const moment = this.moment;
    if (!moment) return;
    const change = { place: this.deck.place(moment), edit };
    this.ink = applied(this.ink, change);
    this.ask({ type: "TalkInk", value: { session: this.deck.session, change } });
  }

  /** Starts a stroke of the tool in hand (the pen or the highlighter) at a point. */
  startStroke(point: InkPoint): void {
    if (this.tool !== "pen" && this.tool !== "highlighter") return;
    const stroke: InkStroke =
      this.tool === "pen"
        ? { tool: "Pen", color: this.penColor, width: this.penWidth, points: [point] }
        : { tool: "Highlighter", color: this.highlighterColor, width: HIGHLIGHTER_WIDTH, points: [point] };
    this.endStroke();
    const moment = this.moment;
    if (!moment) return;
    this.edit({ type: "Start", value: stroke });
    this.drawing = placeKey(this.deck.place(moment));
  }

  /** The stroke being drawn goes on to a point: drawn here at once, told to the host once a frame. */
  extendStroke(point: InkPoint): void {
    const moment = this.moment;
    if (this.drawing === null || !moment || placeKey(this.deck.place(moment)) !== this.drawing) return;
    this.ink = applied(this.ink, { place: this.deck.place(moment), edit: { type: "Extend", value: [point] } });
    if (this.pending.length === 0) requestAnimationFrame(() => this.flush());
    this.pending.push(point);
  }

  /** The stroke is finished: what is left of it is told. */
  endStroke(): void {
    this.flush();
    this.drawing = null;
  }

  /** Tells the host the points drawn since it was last told. */
  private flush(): void {
    const moment = this.moment;
    if (this.pending.length === 0 || !moment) return;
    const change = { place: this.deck.place(moment), edit: { type: "Extend", value: this.pending } as InkEdit };
    this.pending = [];
    this.ask({ type: "TalkInk", value: { session: this.deck.session, change } });
  }

  /** Takes back the last stroke of the moment shown. */
  undoStroke(): void {
    this.endStroke();
    if (this.strokes.length > 0) this.edit({ type: "Undo" });
  }

  /** Rubs out a stroke of the moment shown, by its rank. */
  eraseStroke(rank: number): void {
    this.edit({ type: "Erase", value: rank });
  }

  /** Rubs out every stroke of the moment shown. */
  clearStrokes(): void {
    this.endStroke();
    if (this.strokes.length > 0) this.edit({ type: "Clear" });
  }

  /**
   * The talk is over: its ink goes, here and in the host. A session that stays open after
   * the talk (decker Stage's) so keeps none of it for the next talk.
   */
  forgetInk(): void {
    const places = [...this.ink.keys()];
    this.ink = new Map();
    for (const key of places) {
      const [type, value] = key.split(":");
      const place = { type, value: Number(value) } as InkPlace;
      this.ask({ type: "TalkInk", value: { session: this.deck.session, change: { place, edit: { type: "Clear" } } } });
    }
  }

  /** Starts the timer, or pauses it. */
  toggleTimer(now: number): void {
    this.timer = this.timer.since === null ? started(this.timer, now) : paused(this.timer, now);
  }

  /** Sets the timer back to zero, still running if it ran. */
  resetTimer(now: number): void {
    this.timer = this.timer.since === null ? RESET : started(RESET, now);
  }

  /**
   * Reads a key the speaker pressed. Gives what the app is to do besides (`leave`, or
   * `black`, `next`…, for the app's commands to run), or `null` when the key was only
   * a digit typed, or means nothing here.
   */
  read(key: string): ReturnType<typeof talkKey>["key"] {
    const typed = talkKey(key, this.digits);
    this.digits = typed.key === "jump" ? "" : typed.digits;
    if (typed.key === "jump") {
      const number = jumpNumber(typed.digits);
      if (number !== null) this.jump(number);
    }
    return typed.key;
  }

  /** What the audience is to see now; `null` before the deck has come. */
  get presenting(): Presenting | null {
    const moment = this.audience;
    if (!moment) return null;
    const presenting: Presenting = { showing: this.deck.showing(moment), cover: this.cover };
    // The pointer is on the presenter's slide: it is shown only where the audience sees the same.
    const pointer = this.frozen ? null : this.shownPointer;
    if (pointer) presenting.pointer = pointer;
    return presenting;
  }

  /**
   * Tells the host something the audience is to see. The speaker must know when it did not get
   * through, for the audience still sees what was there before: `refused` says it.
   */
  private ask(call: Call): void {
    this.backend.call(call).then(
      (reply) => (this.refused = reply.type === "Failed" ? reply.value : null),
      (error: unknown) => (this.refused = say("call.failed", { reason: messageOf(error) })),
    );
  }

  /** Tells the host what the audience is to see now, unless it was told already. */
  tell(): void {
    const presenting = this.presenting;
    if (!presenting) return;
    const said = JSON.stringify(presenting);
    if (said === this.told) return;
    this.told = said;
    this.ask({ type: "TalkShow", value: { session: this.deck.session, presenting } });
  }
}
