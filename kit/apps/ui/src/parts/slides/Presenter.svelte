<!--
  The presenter's view of decker Talk: the moment shown, with the pen and the pointer over
  it, the one that comes next, the speaker's notes, where the talk is, the clock and the
  timer, and the slides in a strip to go to any of them; the overview (every slide in a
  grid) over all of it when asked.

  It draws a `Talk` (slides/talk.svelte.ts) and runs nothing itself: its buttons are
  commands of the app's registry, and its keys are read by the app. What the audience sees
  is said in the bar when it differs from the slide shown here (black, white, frozen).
-->
<script lang="ts">
  import { onDestroy, type Snippet } from "svelte";
  import type { CommandId, Registry } from "../../commands/registry";
  import { presentedSlides } from "../../slides/present";
  import type { Talk } from "../../slides/talk.svelte";
  import type { DeckLink } from "../../talk/deck";
  import { PdfDeck } from "../../talk/pdfDeck.svelte";
  import { clockText, elapsed, lengthText } from "../../slides/timer";
  import { say } from "../../words/words";
  import Toolbar from "../Toolbar.svelte";
  import DeckNotes from "../talk/DeckNotes.svelte";
  import InkInput from "../talk/InkInput.svelte";
  import InkTools from "../talk/InkTools.svelte";
  import Overview from "../talk/Overview.svelte";
  import TalkScreen from "../talk/TalkScreen.svelte";
  import SlideStrip from "./SlideStrip.svelte";

  interface Props {
    talk: Talk;
    commands: Registry;
    /** The commands of the bar, in order; "|" leaves a gap. */
    items: (CommandId | "|")[];
    /** The size of the letters of the notes, in pixels. */
    notesSize: number;
    /** Whether every slide is shown in a grid, to jump to one. */
    overview: boolean;
    /** Closes the grid. */
    oncloseoverview: () => void;
    /** Follows a link of a PDF that leads outside (a web page). */
    onaddress: (address: string) => void;
    /** What the app adds to the bar (the rehearsal's times). */
    status?: Snippet;
  }
  let { talk, commands, items, notesSize, overview, oncloseoverview, onaddress, status }: Props = $props();

  const deck = $derived(talk.deck);
  const place = $derived(talk.place);
  const slides = $derived(presentedSlides(talk.moments));
  const pdf = $derived(deck instanceof PdfDeck ? deck : null);

  /** The time now, moved on four times a second for the clock and the timer. */
  let now = $state(Date.now());
  const ticking = setInterval(() => (now = Date.now()), 250);
  /** Whether the mouse moved over the slide lately: the toolbar of the pen shows. */
  let awake = $state(false);
  let sleeping: ReturnType<typeof setTimeout> | undefined;
  onDestroy(() => {
    clearInterval(ticking);
    clearTimeout(sleeping);
  });

  /** The mouse moved over the slide: the toolbar shows, and goes after a while of rest. */
  function stirred(): void {
    awake = true;
    clearTimeout(sleeping);
    sleeping = setTimeout(() => (awake = false), 2500);
  }

  /** A link of a PDF clicked: another page, or an address outside. */
  function follow(link: DeckLink): void {
    if (link.target.type === "Page") talk.show(link.target.value);
    else onaddress(link.target.value);
  }
</script>

<div class="presenter" data-presenter>
  <header class="bar">
    <strong class="place" data-place>
      {#if place}
        {say(deck.kind === "pdf" ? "talk.page" : "talk.place", { number: place.number, count: place.count })}
        {#if place.clicks > 0}· {say("talk.click", { click: place.click, clicks: place.clicks })}{/if}
      {/if}
    </strong>
    {#if talk.digits !== ""}
      <span class="typed" data-typed>{say("talk.typed", { digits: talk.digits })}</span>
    {/if}
    {#if talk.cover === "Black"}
      <span class="badge black" data-black-shown>{say("talk.black")}</span>
    {:else if talk.cover === "White"}
      <span class="badge white" data-white-shown>{say("talk.white")}</span>
    {/if}
    {#if talk.frozen}
      <span class="badge frozen" data-frozen-shown>{say("talk.frozen")}</span>
    {/if}
    {@render status?.()}
    <span class="time" data-clock title={say("talk.clock")}>{clockText(new Date(now))}</span>
    <span class="time" data-timer title={say("talk.timer")} class:stopped={talk.timer.since === null}>
      {lengthText(elapsed(talk.timer, now))}
    </span>
    <Toolbar {commands} {items} />
  </header>

  <div class="middle">
    <section class="current" aria-label={say("talk.now")} onpointermove={stirred}>
      <TalkScreen name="current" {deck} moment={talk.moment} strokes={talk.strokes} pointer={talk.shownPointer}>
        {#snippet over()}
          <InkInput {talk} links={deck.links(talk.moment?.slide ?? null)} onlink={follow} />
        {/snippet}
      </TalkScreen>
      <InkTools {talk} {commands} {awake} />
    </section>
    <aside>
      <section class="next" aria-label={say("talk.next")}>
        <h2>{talk.frozen ? say("talk.audienceSees") : say("talk.next")}</h2>
        {#if talk.frozen}
          <div class="box"><TalkScreen name="frozen" {deck} moment={talk.frozen} strokes={talk.audienceStrokes} /></div>
        {:else if talk.next}
          <div class="box"><TalkScreen name="next" {deck} moment={talk.next} /></div>
        {:else}
          <p class="end" data-end>{say("talk.end")}</p>
        {/if}
      </section>
      <section class="notes">
        <DeckNotes notes={deck.notes(talk.moment?.slide ?? null)} {pdf} page={talk.moment?.slide ?? null} size={notesSize} />
      </section>
    </aside>
  </div>

  <footer>
    <SlideStrip {deck} {slides} current={talk.moment?.slide ?? null} onchoose={(chosen) => talk.show(chosen)} />
  </footer>
</div>

{#if overview}
  <Overview
    {deck}
    {slides}
    current={talk.moment?.slide ?? null}
    onchoose={(chosen) => {
      talk.show(chosen);
      oncloseoverview();
    }}
    onclose={oncloseoverview}
  />
{/if}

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
    flex-wrap: wrap;
  }
  .place {
    font-size: 15px;
  }
  .typed {
    color: var(--accent);
  }
  .badge {
    padding: 1px 8px;
    border-radius: var(--radius);
  }
  .black {
    background: var(--screen);
    color: var(--paper);
  }
  .white {
    border: 1px solid var(--line);
    background: var(--whiteboard);
    color: var(--paper-ink);
  }
  .frozen {
    background: var(--accent);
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
    position: relative;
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
    overflow: hidden;
  }
  footer {
    height: 110px;
    flex: none;
    border-top: 1px solid var(--line);
    background: var(--panel);
  }
</style>
