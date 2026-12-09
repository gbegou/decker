<!--
  The presenter's view of decker Talk: the moment the audience sees, the one that comes
  next, the speaker's notes, where the talk is, the clock and the timer, and the slides
  in a strip to go to any of them. Where the mouse is on the moment shown is where the
  speaker points (`Talk.pointer`; slides/pointer.ts), drawn there too while it is on.

  It draws a `Talk` (slides/talk.svelte.ts) and runs nothing itself: its buttons are
  commands of the app's registry, and its keys are read by the app.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import type { CommandId, Registry } from "../../commands/registry";
  import { findSlide } from "../../slides/model";
  import { pointerOn } from "../../slides/pointer";
  import { presentedSlides } from "../../slides/present";
  import type { Talk } from "../../slides/talk.svelte";
  import { clockText, elapsed, lengthText } from "../../slides/timer";
  import { say } from "../../words/words";
  import Toolbar from "../Toolbar.svelte";
  import Screen from "./Screen.svelte";
  import SlideStrip from "./SlideStrip.svelte";
  import SpeakerNotes from "./SpeakerNotes.svelte";

  interface Props {
    talk: Talk;
    commands: Registry;
    /** The commands of the bar, in order; "|" leaves a gap. */
    items: (CommandId | "|")[];
    /** The size of the letters of the notes, in pixels. */
    notesSize: number;
  }
  let { talk, commands, items, notesSize }: Props = $props();

  const presentation = $derived(talk.presentation);
  const present = (slide: number, click: number) => presentation.present(slide, click);
  const slide = $derived(findSlide(presentation.model, talk.moment?.slide ?? null));
  const nextSlide = $derived(findSlide(presentation.model, talk.next?.slide ?? null));
  const place = $derived(talk.place);

  /** The time now, moved on four times a second for the clock and the timer. */
  let now = $state(Date.now());
  const ticking = setInterval(() => (now = Date.now()), 250);
  onDestroy(() => clearInterval(ticking));

  /** Notes where the mouse is on the slide shown, for the pointer. */
  function pointed(event: PointerEvent): void {
    const drawn = (event.currentTarget as HTMLElement).querySelector("[data-slide]");
    talk.pointer = drawn ? pointerOn(event.clientX, event.clientY, drawn.getBoundingClientRect()) : null;
  }
</script>

<div class="presenter" data-presenter>
  <header class="bar">
    <strong class="place" data-place>
      {#if place}
        {say("talk.place", { number: place.number, count: place.count })}
        {#if place.clicks > 0}· {say("talk.click", { click: place.click, clicks: place.clicks })}{/if}
      {/if}
    </strong>
    {#if talk.digits !== ""}
      <span class="typed" data-typed>{say("talk.typed", { digits: talk.digits })}</span>
    {/if}
    {#if talk.black}
      <span class="black" data-black-shown>{say("talk.black")}</span>
    {/if}
    <span class="time" data-clock title={say("talk.clock")}>{clockText(new Date(now))}</span>
    <span class="time" data-timer title={say("talk.timer")} class:stopped={talk.timer.since === null}>
      {lengthText(elapsed(talk.timer, now))}
    </span>
    <Toolbar {commands} {items} />
  </header>

  <div class="middle">
    <section
      class="current"
      aria-label={say("talk.now")}
      onpointermove={pointed}
      onpointerleave={() => (talk.pointer = null)}
    >
      <Screen
        name="current"
        {present}
        moment={talk.moment}
        {slide}
        size={presentation.size}
        pointer={talk.shownPointer}
      />
    </section>
    <aside>
      <section class="next" aria-label={say("talk.next")}>
        <h2>{say("talk.next")}</h2>
        {#if talk.next}
          <div class="box"><Screen name="next" {present} moment={talk.next} slide={nextSlide} size={presentation.size} /></div>
        {:else}
          <p class="end" data-end>{say("talk.end")}</p>
        {/if}
      </section>
      <section class="notes">
        <SpeakerNotes {slide} size={notesSize} />
      </section>
    </aside>
  </div>

  <footer>
    <SlideStrip
      {presentation}
      slides={presentedSlides(talk.moments)}
      current={talk.moment?.slide ?? null}
      onchoose={(chosen) => talk.show(chosen)}
    />
  </footer>
</div>

<style>
  .presenter {
    display: flex;
    flex-direction: column;
    height: 100vh;
    background: var(--desk);
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 6px 12px;
    background: var(--panel);
    border-bottom: 1px solid var(--line);
  }
  .place {
    font-size: 15px;
  }
  .typed {
    color: var(--accent);
  }
  .black {
    padding: 1px 8px;
    border-radius: var(--radius);
    background: var(--screen);
    color: var(--paper);
  }
  .time {
    font-size: 20px;
    font-variant-numeric: tabular-nums;
  }
  .time:first-of-type {
    margin-left: auto;
  }
  .time.stopped {
    color: var(--ink-soft);
  }
  .middle {
    flex: 1;
    min-height: 0;
    display: flex;
    gap: 10px;
    padding: 10px;
  }
  .current {
    flex: 3;
    min-width: 0;
  }
  aside {
    flex: 2;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .next {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  h2 {
    margin: 0 0 4px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-soft);
  }
  .box {
    flex: 1;
    min-height: 0;
  }
  .end {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    margin: 0;
    background: var(--screen);
    color: var(--paper);
  }
  .notes {
    flex: 1;
    min-height: 0;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
  }
  footer {
    height: 110px;
    flex: none;
    border-top: 1px solid var(--line);
    background: var(--panel);
  }
</style>
