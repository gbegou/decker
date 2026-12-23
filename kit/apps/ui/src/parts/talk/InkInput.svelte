<!--
  What the mouse, a stylus or a finger does on the slide of the presenter's view, by the tool
  in hand (`Talk.tool`): the pen and the highlighter draw, the eraser rubs out the stroke it
  touches, the laser shows the audience a red dot. With no tool, the links of a PDF can be
  clicked, and the pointer's key (L) held shows the dot.

  Pointer events serve all three kinds of device the same way; the pressure of a stylus comes
  with them (`pressure`, 0.5 for a mouse button held), and the points the browser gathered
  between two events (`getCoalescedEvents`) keep a quick line smooth.
-->
<script lang="ts">
  import { pointerOn } from "../../slides/pointer";
  import type { Talk } from "../../slides/talk.svelte";
  import type { DeckLink } from "../../talk/deck";
  import { inkPoint, strokeAt } from "../../talk/ink";
  import { say } from "../../words/words";

  interface Props {
    talk: Talk;
    /** The links of the slide shown (a PDF's). */
    links: DeckLink[];
    /** Follows a link. */
    onlink: (link: DeckLink) => void;
  }
  let { talk, links, onlink }: Props = $props();

  let area: HTMLDivElement | undefined = $state();
  /** Whether a stroke or a rubbing is going on (the button, stylus or finger is down). */
  let down = false;

  const drawing = $derived(talk.tool === "pen" || talk.tool === "highlighter" || talk.tool === "eraser");

  /** The point of ink under an event. */
  function pointOf(event: PointerEvent): ReturnType<typeof inkPoint> | null {
    if (!area) return null;
    // A mouse gives 0.5 while a button is held: that is no pressure at all.
    const pressure = event.pointerType === "pen" ? event.pressure : 0;
    return inkPoint(event.clientX, event.clientY, area.getBoundingClientRect(), pressure);
  }

  /** Rubs out the stroke under an event, if any. */
  function rub(event: PointerEvent): void {
    const point = pointOf(event);
    if (!point) return;
    const rank = strokeAt(talk.strokes, point, 80, talk.deck.size.height / talk.deck.size.width);
    if (rank !== null) talk.eraseStroke(rank);
  }

  function pressed(event: PointerEvent): void {
    if (!drawing || event.button !== 0) return;
    event.preventDefault();
    area?.setPointerCapture(event.pointerId);
    down = true;
    if (talk.tool === "eraser") return rub(event);
    const point = pointOf(event);
    if (point) talk.startStroke(point);
  }

  function moved(event: PointerEvent): void {
    if (area) talk.pointer = pointerOn(event.clientX, event.clientY, area.getBoundingClientRect());
    if (!down) return;
    if (talk.tool === "eraser") return rub(event);
    const events = event.getCoalescedEvents?.() ?? [];
    for (const one of events.length > 0 ? events : [event]) {
      const point = pointOf(one);
      if (point) talk.extendStroke(point);
    }
  }

  function released(): void {
    if (!down) return;
    down = false;
    talk.endStroke();
  }
</script>

<div
  class="input"
  class:drawing
  class:laser={talk.tool === "laser"}
  bind:this={area}
  data-ink-input={talk.tool}
  role="presentation"
  onpointerdown={pressed}
  onpointermove={moved}
  onpointerup={released}
  onpointercancel={released}
  onpointerleave={() => (talk.pointer = null)}
>
  {#if !drawing}
    {#each links as link}
      {@const leads = link.target.type === "Page" ? say("talk.linkPage", { number: link.target.value + 1 }) : link.target.value}
      <button
        type="button"
        class="link"
        aria-label={leads}
        data-tip={leads}
        data-link={link.target.type === "Page" ? `page:${link.target.value}` : link.target.value}
        style:left="{link.x * 100}%"
        style:top="{link.y * 100}%"
        style:width="{link.width * 100}%"
        style:height="{link.height * 100}%"
        onclick={() => onlink(link)}
      ></button>
    {/each}
  {/if}
</div>

<style>
  .input {
    position: absolute;
    inset: 0;
  }
  /* While drawing, the finger draws instead of scrolling or zooming the window. */
  .input.drawing {
    touch-action: none;
    cursor: crosshair;
  }
  .input.laser {
    cursor: none;
  }
  .link {
    position: absolute;
    padding: 0;
    border: 0;
    background: none;
    cursor: pointer;
  }
  .link:hover {
    outline: 2px solid var(--accent-soft);
  }
</style>
