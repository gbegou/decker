// The presenter's side of decker Talk: which moment is shown, whether the audience
// sees black, where the speaker points, the digits of a slide being typed, the timer.
//
// The logic is in `present.ts` and `timer.ts`, plain functions with tests; this class
// only keeps the state between them, as `$state` the components draw, and tells the
// host what the audience is to see (`SlidesShowMoment`): the audience's window
// follows the same session and shows what the host pushes (see `follow.svelte.ts`).

import type { Backend } from "../backend/backend";
import type { Pointer } from "../wire/Pointer";
import type { Presenting } from "../wire/Presenting";
import type { SlideId } from "../wire/SlideId";
import type { OpenPresentation } from "./open.svelte";
import {
  jumpNumber,
  momentsOf,
  nextMoment,
  placeOf,
  rankOfNumber,
  startAt,
  stepped,
  talkKey,
  type Moment,
  type Place,
} from "./present";
import { shownPointer } from "./pointer";
import { paused, RESET, started, type Timer } from "./timer";

/** What a speaker can ask by a key or a button. */
export type TalkMove = "next" | "previous" | "first" | "last";

export class Talk {
  /** The rank of the moment shown among the moments. */
  rank = $state(0);
  /** Whether the audience sees a black screen. */
  black = $state(false);
  /** Whether the pointer is turned on (a button), for the audience to see. */
  pointing = $state(false);
  /** Whether the pointer's key (L) is held: the pointer shows while it is. */
  holding = $state(false);
  /** Where the speaker points on the slide of the presenter's view; `null` off it. */
  pointer = $state<Pointer | null>(null);
  /** The digits of a slide's number typed so far, before Enter. */
  digits = $state("");
  /** The timer of the talk. */
  timer = $state<Timer>(RESET);

  /** The presentation, opened by this window. */
  readonly presentation: OpenPresentation;
  /** Every moment of the presentation, hidden slides left out: they follow the model. */
  readonly moments: Moment[];

  /** The last moment told to the host, so that the same is not told twice. */
  private told = "";

  constructor(
    private backend: Backend,
    presentation: OpenPresentation,
  ) {
    this.presentation = presentation;
    // A `$derived` made in the constructor, where the presentation is known.
    this.moments = $derived(presentation.model ? momentsOf(presentation.model) : []);
  }

  /** The moment shown; `null` while the presentation has not come, or has no slide to present. */
  get moment(): Moment | null {
    return this.moments[Math.min(this.rank, this.moments.length - 1)] ?? null;
  }

  /** The moment that comes next: the next click, or the next slide. */
  get next(): Moment | null {
    return nextMoment(this.moments, Math.min(this.rank, this.moments.length - 1));
  }

  /** Where the moment shown is. */
  get place(): Place | null {
    return placeOf(this.moments, Math.min(this.rank, this.moments.length - 1));
  }

  /** Goes on, back, or to an end. */
  go(move: TalkMove): void {
    this.rank = stepped(this.rank, move, this.moments.length);
  }

  /** Shows the slide of a number (from 1), as it first appears. Gives whether there is one. */
  jump(number: number): boolean {
    const rank = rankOfNumber(this.moments, number);
    if (rank !== null) this.rank = rank;
    return rank !== null;
  }

  /** Shows a slide as it first appears (a slide hidden is not presented: nothing happens). */
  show(slide: SlideId): void {
    if (this.moments.some((moment) => moment.slide === slide)) this.rank = startAt(this.moments, slide);
  }

  /** Blacks the audience's screen, or brings the slide back. */
  toggleBlack(): void {
    this.black = !this.black;
  }

  /** Turns the pointer on, or off. */
  togglePointer(): void {
    this.pointing = !this.pointing;
  }

  /** The pointer the audience sees; `null` when it is off or off the slide. */
  get shownPointer(): Pointer | null {
    return shownPointer(this.pointer, this.pointing || this.holding);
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

  /** Tells the host what the audience is to see now, unless it was told already. */
  tell(): void {
    const moment = this.moment;
    if (!moment) return;
    const presenting: Presenting = { slide: moment.slide, click: moment.click, black: this.black };
    const pointer = this.shownPointer;
    if (pointer) presenting.pointer = pointer;
    const said = JSON.stringify(presenting);
    if (said === this.told) return;
    this.told = said;
    const session = this.presentation.session;
    void this.backend.call({ type: "SlidesShowMoment", value: { session, moment: presenting } });
  }
}
