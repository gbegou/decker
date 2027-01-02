<!--
  The canvas of a presentation, with the clicks of the slide under it: a bar that says
  whether everything is on the slide (as it is edited, and as in the handout) or how it is
  at a click, and goes from click to click. Going on by one plays the builds in place.

  Viewed at a click, the elements are where they are then, and dragging one says where it
  goes at that click: the easiest way to make something move. The bar shows only for a
  slide with builds.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import { ClickView } from "../../slides/clickView";
  import { drawable, hold, release, type HeldLayers } from "../../slides/layers";
  import { findSlide } from "../../slides/model";
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { placeholdersOf } from "../../slides/placeholders";
  import type { Snapping } from "../../slides/snap";
  import type { PathTool } from "../../slides/source";
  import type { CommentId } from "../../wire/CommentId";
  import type { Slide } from "../../wire/Slide";
  import { say } from "../../words/words";
  import PathLayer from "./PathLayer.svelte";
  import Canvas from "./Canvas.svelte";
  import CommentMarks from "./CommentMarks.svelte";
  import Icon from "../../icons/Icon.svelte";

  interface Props {
    presentation: OpenPresentation;
    /** 1 fits the slide in the space there is. */
    zoom: number;
    /** Called to open the menu of a word being typed in: where, in pixels of the window. */
    oncontext?: (x: number, y: number) => void;
    /** Called to open the menu of what is selected on the slide: where. */
    onmenu?: (x: number, y: number) => void;
    /** Called at Escape when nothing is chosen. */
    onleave?: () => void;
    /** The tool of paths in hand; `null` for none. */
    pathTool?: PathTool | null;
    /** Called when the tool of paths is done with. */
    onpathdone?: () => void;
    /** What a drag snaps to, and the grid drawn. */
    snapping?: Snapping;
    /** Opens a comment in the panel of comments. */
    oncomment?: (id: CommentId) => void;
  }
  let { presentation, zoom, oncontext, onmenu, onleave, pathTool = null, onpathdone = () => {}, snapping, oncomment = () => {} }: Props = $props();

  let canvas: Canvas | undefined = $state();
  const slide = $derived(findSlide(presentation.model, presentation.slide));
  const last = $derived(presentation.clicks);
  const click = $derived(presentation.viewedClick);

  /** The width the pictures of the slide are asked for; 0 before the canvas has said. */
  let wide = $state(0);
  /** The layers drawn, of the slide as it was at a revision. */
  let drawn = $state.raw<{ slide: Slide; held: HeldLayers; revision: number } | null>(null);
  onDestroy(() => drawn && release(drawn.held));

  // The layers are asked when a click is first viewed, after each change of the slide, and for
  // another zoom; those before stay until they come.
  $effect(() => {
    const [asked, viewed, revision, width] = [slide, click !== null, presentation.modelRevision, wide];
    if (!asked || !viewed || width === 0) {
      take(null);
      return;
    }
    void presentation.layers(asked.id, width).then(async (found) => {
      if (!found) return;
      const held = hold(found);
      await drawable(held);
      if (asked === slide && click !== null && width === wide) take({ slide: asked, held, revision });
      else release(held);
    });
  });

  /** Draws other layers, and gives back those before. */
  function take(next: typeof drawn): void {
    const before = drawn;
    drawn = next;
    if (before) release(before.held);
  }

  /** What the canvas works on: the slide at the click viewed, else the presentation. */
  const source = $derived(
    click !== null && drawn && drawn.slide.id === slide?.id
      ? new ClickView(presentation, drawn, click, () => presentation.viewClick(null))
      : presentation,
  );

  /** Gives the keyboard to the canvas. */
  export function focus(): void {
    canvas?.focus();
  }

  /** Gives the keyboard to the text about to be made. */
  export function typeNext(): void {
    canvas?.typeNext();
  }

  /** Selects the title of a presentation just made, to type over it. */
  export function typeTitle(): void {
    canvas?.typeTitle();
  }

  /** Takes a key pressed while nothing in the window has the keyboard. */
  export function strayKey(event: KeyboardEvent): void {
    canvas?.strayKey(event);
  }

  /** Starts naming an entry or an acronym in the text being typed, as `@` does. */
  export function name(): void {
    canvas?.name();
  }
</script>

{#snippet pathLayer(scale: number)}
  {#if pathTool}<PathLayer source={presentation} tool={pathTool} {scale} ondone={onpathdone} />{/if}
{/snippet}

{#snippet marks(scale: number)}
  {#if slide && !presentation.design}
    <CommentMarks comments={presentation.model?.review.comments ?? []} {slide} frames={source.frames} size={source.size} {scale} onopen={oncomment} />
  {/if}
{/snippet}

<div class="canvas">
  <div class="slide"><Canvas bind:this={canvas} bind:wide {source} {zoom} {oncontext} {onmenu} {onleave} {snapping} places={placeholdersOf(presentation.model, presentation.design)} marks={marks} over={pathTool ? pathLayer : undefined} /></div>
  {#if last > 0}
    <div class="clicks" role="toolbar" aria-label={say("clicks.title")} data-clicks={click ?? "all"}>
      <button type="button" aria-pressed={click === null} data-view-click="all" data-tip={say("clicks.allHint")} onclick={() => presentation.viewClick(null)}>
        {say("clicks.all")}
      </button>
      <span class="gap"></span>
      <button type="button" disabled={click === null} data-tip={say("clicks.previous")} aria-label={say("clicks.previous")} onclick={() => presentation.stepClick(-1)}><Icon name="previous" /></button>
      {#each { length: Math.max(last, click ?? 0) + 1 } as _, at}
        <button
          type="button"
          class="click"
          aria-pressed={click === at}
          data-view-click={at}
          data-tip={at === 0 ? say("clicks.start") : say("builds.click", { click: at })}
          onclick={() => presentation.viewClick(at)}>{at}</button
        >
      {/each}
      <button type="button" disabled={click !== null && click >= last} data-tip={say("clicks.next")} aria-label={say("clicks.next")} data-next-click onclick={() => presentation.stepClick(1)}><Icon name="next" /></button>
      <button type="button" disabled={click !== null && click > last} data-tip={say("clicks.new")} aria-label={say("clicks.new")} data-new-click onclick={() => presentation.viewClick(last + 1)}><Icon name="plus" /></button>
      <span class="hint">{click === null ? "" : say(click === 0 ? "clicks.hintStart" : "clicks.hint", { click })}</span>
    </div>
  {/if}
</div>

<style>
  .canvas {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .slide {
    flex: 1;
    min-height: 0;
  }
  .clicks {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 4px 12px;
    background: var(--panel);
    border-top: 1px solid var(--line);
    overflow-x: auto;
    white-space: nowrap;
  }
  .gap {
    width: 8px;
  }
  .hint {
    flex: 1 1 120px;
    min-width: 120px;
    margin-left: 10px;
    color: var(--ink-soft);
    white-space: normal;
  }
  .click {
    min-width: 26px;
    text-align: center;
  }
  button {
    padding: 2px 6px;
    border-color: transparent;
    background-color: transparent;
  }
  button[aria-pressed="true"] {
    background-color: var(--accent-soft);
    color: var(--accent);
  }
</style>
