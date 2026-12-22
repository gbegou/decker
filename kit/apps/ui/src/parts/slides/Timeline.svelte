<!--
  The builds of the slide shown, click by click: one row a click, listing what changes
  then by the name of each element ("Curve appears", "Runs · row 2"). A click on the head
  of a row shows the slide at that click on the canvas (SlideCanvas.svelte). A click on an entry selects its
  element (its builds are then in its panel). The ▶ of a row plays the slide from the
  click before to that click, as decker Talk shows it (`Screen`, with its transitions),
  in a preview over the window; ← and → go through the clicks there, Escape closes it.
-->
<script lang="ts">
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { timelineRows } from "../../slides/builds";
  import type { Moment } from "../../slides/present";
  import type { Slide } from "../../wire/Slide";
  import { say } from "../../words/words";
  import Screen from "./Screen.svelte";

  interface Props {
    presentation: OpenPresentation;
    /** The slide shown. */
    slide: Slide;
  }
  let { presentation, slide }: Props = $props();

  const rows = $derived(timelineRows(slide));
  /** The click the preview shows; `null` while it is closed. */
  let previewed = $state<number | null>(null);
  /** The moment the preview shows: first the click before, then the click asked, so its builds play. */
  let moment = $state<Moment | null>(null);
  let dialog: HTMLDivElement | undefined = $state();

  /** Opens the preview at a click, playing its builds from the click before. */
  function play(click: number): void {
    moment = { slide: slide.id, click: Math.max(0, click - 1) };
    previewed = click;
    setTimeout(() => {
      if (previewed === click) moment = { slide: slide.id, click };
    }, 400);
  }

  // The preview takes the keyboard as soon as it opens.
  $effect(() => {
    dialog?.focus();
  });

  /** The keys of the preview: the arrows go through the clicks, Escape closes it. */
  function onkey(event: KeyboardEvent): void {
    if (previewed === null) return;
    const last = rows.length;
    if (event.key === "Escape") previewed = null;
    else if (event.key === "ArrowRight" || event.key === " ") previewed = Math.min(last, previewed + 1);
    else if (event.key === "ArrowLeft") previewed = Math.max(0, previewed - 1);
    else return;
    event.preventDefault();
    event.stopPropagation();
    moment = previewed === null ? null : { slide: slide.id, click: previewed };
  }

  /** Selects an element of the slide. */
  function choose(element: number): void {
    presentation.select({ type: "Elements", value: { container: { type: "Slide", value: slide.id }, elements: [element] } });
  }
</script>

<section class="timeline" aria-label={say("builds.timeline")} data-timeline>
  <h3>{say("builds.timeline")}</h3>
  {#each rows as row (row.click)}
    <div class="row" data-click={row.click}>
      <div class="head">
        <button type="button" class="entry" class:viewed={presentation.viewedClick === row.click} onclick={() => presentation.viewClick(row.click)}>
          {say("builds.click", { click: row.click })}
        </button>
        <button type="button" data-play={row.click} title={say("builds.play")} aria-label={say("builds.play")} onclick={() => play(row.click)}>▶</button>
      </div>
      {#each row.entries as entry (`${entry.element}-${entry.index}-${entry.part}`)}
        <button type="button" class="entry" data-entry={entry.element} onclick={() => choose(entry.element)}>
          {entry.label} · {say(entry.what, { part: entry.part })}
          {#if entry.after}<span class="after">{say("builds.afterShort")}</span>{/if}
        </button>
      {:else}
        <span class="empty">{say("builds.nothing")}</span>
      {/each}
    </div>
  {/each}
</section>

{#if previewed !== null}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div
    class="preview"
    role="dialog"
    aria-modal="true"
    aria-label={say("builds.preview")}
    tabindex="0"
    bind:this={dialog}
    onkeydown={onkey}
    data-preview
  >
    <div class="frame">
      <Screen
        present={(id, click) => presentation.present(id, click)}
        layers={(id) => presentation.layers(id)}
        {moment}
        {slide}
        size={presentation.size}
        transitions
        name="builds-preview"
      />
    </div>
    <p>
      {say("builds.previewAt", { click: previewed, last: rows.length })}
      <button type="button" onclick={() => (previewed = null)}>{say("builds.close")}</button>
    </p>
  </div>
{/if}

<style>
  .timeline {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  h3 {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
  }
  .row {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 4px 0;
    border-top: 1px solid var(--line);
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    color: var(--ink-soft);
  }
  .entry {
    text-align: left;
    border: 0;
    background: none;
    padding: 2px 4px;
    border-radius: var(--radius);
    cursor: pointer;
  }
  .entry:hover,
  .entry:focus-visible {
    background: var(--hover, rgba(0, 0, 0, 0.06));
  }
  .after,
  .empty {
    color: var(--ink-soft);
    margin-left: 6px;
  }
  .viewed {
    background: var(--accent-soft);
  }
  .head [data-play] {
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
    padding: 0 8px;
    cursor: pointer;
  }
  .preview {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    background: rgba(0, 0, 0, 0.82);
    outline: none;
  }
  .frame {
    position: relative;
    width: min(80vw, 140vh);
    aspect-ratio: 16 / 9;
  }
  .preview p {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0;
    color: white;
  }
  .preview p button {
    border: 1px solid rgba(255, 255, 255, 0.6);
    border-radius: var(--radius);
    background: transparent;
    color: white;
    padding: 3px 10px;
    cursor: pointer;
  }
</style>
