<!--
  The sorter: the slides as small pictures in a strip, in order.

  A click shows a slide and chooses it (Shift or Control adds it to those chosen); a
  drag moves the slides chosen to where it ends; Delete deletes them; the arrows go to
  the slide before or after. The button at the bottom adds a slide after the one shown.
  A hidden slide is drawn pale, with a mark.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import type { SlideId } from "../../wire/SlideId";
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { findSlide } from "../../slides/model";
  import { SlideImages } from "../../slides/pages";
  import { afterSorterClick, chosenSlides } from "../../slides/selection";
  import { gapAt, movesAnything, moveTarget } from "../../slides/sorter";
  import { say } from "../../words/words";

  interface Props {
    presentation: OpenPresentation;
    /** Adds a slide after the one shown (the app's command, with its layout). */
    onadd: () => void;
  }
  let { presentation, onadd }: Props = $props();

  /** How far the mouse must go before a press becomes a drag, in pixels. */
  const START = 4;

  const images = new SlideImages();
  onDestroy(() => images.clear());

  let list: HTMLOListElement | undefined = $state();
  /** The slides chosen, or the one shown when none is chosen in the sorter. */
  const chosen = $derived.by(() => {
    const slides = chosenSlides(presentation.selection);
    return slides.length > 0 ? slides : presentation.slide === null ? [] : [presentation.slide];
  });

  /** A drag under way: where it started, the slides it moves, and the gap it would end in. */
  let drag: { start: number; moving: SlideId[]; begun: boolean } | null = null;
  let gap: number | null = $state(null);

  /** The middles of the thumbnails on screen, top to bottom. */
  function middles(): number[] {
    const items = list?.querySelectorAll<HTMLElement>("[data-slide-item]") ?? [];
    return [...items].map((item) => {
      const box = item.getBoundingClientRect();
      return box.top + box.height / 2;
    });
  }

  function pressed(event: PointerEvent, slide: SlideId): void {
    if (event.button !== 0) return;
    const add = event.shiftKey || event.ctrlKey || event.metaKey;
    const selection = afterSorterClick(presentation.selection, slide, add);
    presentation.select(selection);
    list?.focus({ preventScroll: true });
    if (add) return;
    const moving = chosen.includes(slide) && chosen.length > 1 ? chosen : [slide];
    drag = { start: event.clientY, moving, begun: false };
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }

  function movedOver(event: PointerEvent): void {
    if (!drag) return;
    if (!drag.begun && Math.abs(event.clientY - drag.start) < START) return;
    drag.begun = true;
    gap = gapAt(middles(), event.clientY);
  }

  function released(): void {
    const done = drag;
    drag = null;
    const at = gap;
    gap = null;
    if (!done?.begun || at === null) return;
    const to = moveTarget(presentation.slides, done.moving, at);
    if (!movesAnything(presentation.slides, done.moving, to)) return;
    // The slides moved are those chosen: they are chosen before the move.
    presentation.select({ type: "Slides", value: done.moving });
    presentation.run({ type: "MoveSlides", value: { to } });
  }

  function keyDown(event: KeyboardEvent): void {
    const at = presentation.slide === null ? -1 : presentation.slides.indexOf(presentation.slide);
    if (event.key === "Delete" || event.key === "Backspace") {
      if (chosen.length === 0) return;
      presentation.select({ type: "Slides", value: chosen });
      presentation.run({ type: "Delete" });
    } else if (event.key === "ArrowUp" || event.key === "ArrowDown") {
      const next = presentation.slides[at + (event.key === "ArrowUp" ? -1 : 1)];
      if (next !== undefined) presentation.select({ type: "Slides", value: [next] });
    } else {
      return;
    }
    event.preventDefault();
  }
</script>

<section class="sorter" aria-label={say("sorter.title")}>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <ol bind:this={list} tabindex="0" onkeydown={keyDown}>
    {#each presentation.slides as slide, rank (slide)}
      {@const page = presentation.pages.get(slide)}
      {@const hidden = findSlide(presentation.model, slide)?.attrs.hidden ?? false}
      {#if gap === rank}<li class="drop" aria-hidden="true"></li>{/if}
      <li
        data-slide-item={slide}
        class:shown={presentation.slide === slide}
        class:chosen={chosen.includes(slide)}
        class:hidden
        aria-label={say("sorter.slide", { number: rank + 1 })}
        aria-current={presentation.slide === slide ? "true" : undefined}
        onpointerdown={(event) => pressed(event, slide)}
        onpointermove={movedOver}
        onpointerup={released}
        onpointercancel={released}
      >
        <span class="rank">{rank + 1}</span>
        <div class="thumb" style:aspect-ratio="{presentation.size.width} / {presentation.size.height}">
          {#if page}<img src={images.of(slide, page)} alt="" draggable="false" />{/if}
        </div>
        {#if hidden}<span class="mark">{say("sorter.hidden")}</span>{/if}
      </li>
    {/each}
    {#if gap === presentation.slides.length}<li class="drop" aria-hidden="true"></li>{/if}
  </ol>
  <button type="button" class="add" data-sorter-add onclick={onadd}>+ {say("sorter.add")}</button>
</section>

<style>
  .sorter {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--panel);
  }
  ol {
    flex: 1;
    margin: 0;
    padding: 10px 10px 10px 4px;
    list-style: none;
    overflow-y: auto;
    outline: none;
  }
  li {
    display: grid;
    grid-template-columns: 22px 1fr;
    align-items: start;
    margin-bottom: 10px;
    cursor: pointer;
    user-select: none;
    touch-action: none;
  }
  .rank {
    padding-top: 2px;
    text-align: right;
    padding-right: 6px;
    font-size: 11px;
    color: var(--ink-soft);
  }
  .thumb {
    background: var(--paper);
    border-radius: 2px;
    box-shadow: 0 0 0 1px var(--line);
    overflow: hidden;
  }
  li.chosen .thumb {
    box-shadow: 0 0 0 2px var(--accent-soft);
  }
  li.shown .thumb {
    box-shadow: 0 0 0 2px var(--accent);
  }
  li.hidden .thumb {
    opacity: 0.4;
  }
  .mark {
    grid-column: 2;
    font-size: 11px;
    color: var(--ink-soft);
  }
  img {
    display: block;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }
  .drop {
    height: 2px;
    margin: -6px 0 4px 22px;
    background: var(--accent);
    cursor: default;
  }
  .add {
    margin: 8px;
    padding: 6px;
    border: 1px dashed var(--line);
    border-radius: var(--radius);
    background: none;
    cursor: pointer;
    color: var(--ink-soft);
  }
  .add:hover {
    background: var(--hover);
  }
</style>
