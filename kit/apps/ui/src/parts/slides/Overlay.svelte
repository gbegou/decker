<!--
  What the canvas draws over the page of a slide: the frames of the elements, the
  frame of what is selected with its handles and the knob that turns it, the outlines
  of what is being dragged, and the guides of a snap.

  It only draws (it lets the mouse through); the canvas decides what a click means.
  It is an SVG picture whose units are points of the slide, laid over the page at its
  size on screen.
-->
<script lang="ts">
  import type { ElementFrame } from "../../wire/ElementFrame";
  import type { Size } from "../../wire/Size";
  import { boundsOf, centerOf, HANDLES, handlePoint, rotateKnob, type Turned } from "../../slides/geometry";
  import type { Guides } from "../../slides/snap";

  interface Props {
    /** The size of the slide, in points. */
    size: Size;
    /** How many pixels a point takes on screen. */
    scale: number;
    /** Every frame of the slide (drawn invisible, for tests and screen readers to find). */
    frames: ElementFrame[];
    /** The frames of the elements selected. */
    chosen: ElementFrame[];
    /** The outlines of what is being dragged, where it would go. */
    ghosts: Turned[];
    /** The lines a drag snapped to. */
    guides: Guides;
    /** How big a handle is drawn, and how far the knob is above the frame, in pixels. */
    handle: number;
    stem: number;
  }
  let { size, scale, frames, chosen, ghosts, guides, handle, stem }: Props = $props();

  /** The frame the handles are on: that of the one element chosen, or the box around several. */
  const handled = $derived.by((): Turned | null => {
    if (chosen.length === 1) return chosen[0]!;
    if (chosen.length > 1) return { rect: boundsOf(chosen.map((frame) => frame.rect)), rotation: 0 };
    return null;
  });

  /** The SVG transform that turns a frame about its centre. */
  function turn(frame: Turned): string {
    const center = centerOf(frame.rect);
    return `rotate(${frame.rotation} ${center.x} ${center.y})`;
  }

  /** A size on screen, in points of the slide. */
  const points = (pixels: number) => pixels / scale;
</script>

<svg
  class="overlay"
  viewBox="0 0 {size.width} {size.height}"
  width={size.width * scale}
  height={size.height * scale}
  aria-hidden="true"
>
  {#each frames as frame (frame.element)}
    {#if frame.group === null}
      <rect
        class="frame"
        class:chosen={chosen.includes(frame)}
        data-element={frame.element}
        x={frame.rect.x}
        y={frame.rect.y}
        width={frame.rect.width}
        height={frame.rect.height}
        transform={turn(frame)}
      />
    {/if}
  {/each}
  {#if chosen.length > 1}
    {#each chosen as frame (frame.element)}
      <rect class="outline" x={frame.rect.x} y={frame.rect.y} width={frame.rect.width} height={frame.rect.height} transform={turn(frame)} />
    {/each}
  {/if}
  {#if handled && ghosts.length === 0}
    <g transform={turn(handled)}>
      <rect class="selection" x={handled.rect.x} y={handled.rect.y} width={handled.rect.width} height={handled.rect.height} />
      {#each HANDLES as name}
        {@const at = handlePoint(handled.rect, name)}
        <rect
          class="handle"
          data-handle={name}
          x={at.x - points(handle) / 2}
          y={at.y - points(handle) / 2}
          width={points(handle)}
          height={points(handle)}
        />
      {/each}
    </g>
    {#if chosen.length === 1}
      {@const knob = rotateKnob(handled, points(stem))}
      {@const top = rotateKnob(handled, 0)}
      <line class="stem" x1={top.x} y1={top.y} x2={knob.x} y2={knob.y} />
      <circle class="knob" data-handle="rotate" cx={knob.x} cy={knob.y} r={points(handle) * 0.7} />
    {/if}
  {/if}
  {#each ghosts as ghost}
    <rect class="ghost" x={ghost.rect.x} y={ghost.rect.y} width={ghost.rect.width} height={ghost.rect.height} transform={turn(ghost)} />
  {/each}
  {#each guides.xs as x}
    <line class="guide" x1={x} y1="0" x2={x} y2={size.height} />
  {/each}
  {#each guides.ys as y}
    <line class="guide" x1="0" y1={y} x2={size.width} y2={y} />
  {/each}
</svg>

<style>
  .overlay {
    position: absolute;
    left: 0;
    top: 0;
    overflow: visible;
    pointer-events: none;
  }
  .frame {
    fill: none;
    stroke: none;
  }
  .outline,
  .selection {
    fill: none;
    stroke: var(--accent);
    stroke-width: 1.5px;
    vector-effect: non-scaling-stroke;
  }
  .handle,
  .knob {
    fill: var(--paper);
    stroke: var(--accent);
    stroke-width: 1.5px;
    vector-effect: non-scaling-stroke;
  }
  .stem {
    stroke: var(--accent);
    stroke-width: 1px;
    vector-effect: non-scaling-stroke;
  }
  .ghost {
    fill: var(--accent-soft);
    stroke: var(--accent);
    stroke-width: 1px;
    stroke-dasharray: 4 3;
    vector-effect: non-scaling-stroke;
  }
  .guide {
    stroke: var(--error);
    stroke-width: 1px;
    vector-effect: non-scaling-stroke;
  }
</style>
