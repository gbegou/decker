<!--
  What the canvas draws over the page of a slide: the frames of the elements, the
  frame of what is selected with its handles and the knob that rotates it, the outlines
  of what is being dragged, the guides of a snap, and a rubber band. While the text of an element is
  typed: the caret (blinking) and the boxes behind the selected letters, which the
  session gives as if the element were not rotated, drawn rotated with it.

  It only draws (it lets the mouse through); the canvas decides what a click means.
  It is an SVG picture whose units are points of the slide, laid over the page at its
  size on screen.
-->
<script lang="ts">
  import type { ElementFrame } from "../../wire/ElementFrame";
  import type { Rect } from "../../wire/Rect";
  import type { Size } from "../../wire/Size";
  import type { TextShown } from "../../wire/TextShown";
  import { boundsOf, centerOf, HANDLES, handlePoint, rotateKnob, type Rotated } from "../../slides/geometry";
  import { gridLines, type Guides } from "../../slides/snap";
  import { placeholderName } from "../../slides/placeholders";
  import { wave, type Underline } from "../../slides/spelling";

  interface Props {
    /** The size of the slide, in points. */
    size: Size;
    /** How many pixels a point takes on screen. */
    scale: number;
    /** Every frame of the slide (drawn invisible, for tests and screen readers to find). */
    frames: ElementFrame[];
    /** The frames of the elements selected. */
    chosen: ElementFrame[];
    /** Whether something selected is locked: it stays where it is, so there is no handle to drag. */
    held?: boolean;
    /** The outlines of what is being dragged, where it would go. */
    ghosts: Rotated[];
    /** The lines a drag snapped to. */
    guides: Guides;
    /** How big a handle is drawn, and how far the knob is above the frame, in pixels. */
    handle: number;
    stem: number;
    /** The frame of the element whose text is typed, if any. */
    edited: ElementFrame | null;
    /** The caret and the selected letters in it, in its own directions. */
    text: TextShown | null;
    /** Whether the caret blinks: the keyboard is in the text. */
    blinking: boolean;
    /** The rubber band being drawn, if any. */
    band?: Rect | null;
    /** The wavy lines under misspelled words of the slide, each with the frame it rotates with. */
    squiggles?: { line: Underline; frame: ElementFrame }[];
    /** The boxes behind what the find bar found, each with the frame it rotates with. */
    finds?: { line: Underline; frame: ElementFrame }[];
    /** The side of the squares of the grid drawn under the rest, in points; `null` for none. */
    grid?: number | null;
    /** The placeholders of the layout being edited, outlined with their names. */
    places?: { name: string; rect: Rect }[];
  }
  let { size, scale, frames, chosen, held = false, ghosts, guides, handle, stem, edited, text, blinking, band = null, squiggles = [], finds = [], grid = null, places = [] }: Props = $props();

  /** The frame the handles are on: that of the one element chosen, or the box around several. */
  const handled = $derived.by((): Rotated | null => {
    if (chosen.length === 1) return chosen[0]!;
    if (chosen.length > 1) return { rect: boundsOf(chosen.map((frame) => frame.rect)), rotation: 0 };
    return null;
  });

  /** The SVG transform that rotates a frame about its center. */
  function rotate(frame: Rotated): string {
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
  {#each places as { name, rect } (name)}
    <rect class="placeholder" data-placeholder-outline={name} x={rect.x} y={rect.y} width={rect.width} height={rect.height} />
    <text class="placeholder-name" x={rect.x + points(6)} y={rect.y + points(16)} font-size={points(12)}>{placeholderName(name)}</text>
  {/each}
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
        transform={rotate(frame)}
      />
    {/if}
  {/each}
  {#if chosen.length > 1}
    {#each chosen as frame (frame.element)}
      <rect class="outline" x={frame.rect.x} y={frame.rect.y} width={frame.rect.width} height={frame.rect.height} transform={rotate(frame)} />
    {/each}
  {/if}
  {#if handled && ghosts.length === 0}
    <g transform={rotate(handled)}>
      <rect class="selection" x={handled.rect.x} y={handled.rect.y} width={handled.rect.width} height={handled.rect.height} />
      {#each held ? [] : HANDLES as name}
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
    {#if held}
      <!-- A padlock at the corner, for who wonders why it does not move. -->
      <g class="padlock" data-padlock transform="{rotate(handled)} translate({handled.rect.x + handled.rect.width} {handled.rect.y}) scale({points(1)})">
        <circle r="10" />
        <path d="M-4 -1h8v5.5h-8z M-2.5 -1v-2a2.5 2.5 0 0 1 5 0v2" />
      </g>
    {:else if chosen.length === 1}
      {@const knob = rotateKnob(handled, points(stem))}
      {@const top = rotateKnob(handled, 0)}
      <line class="stem" x1={top.x} y1={top.y} x2={knob.x} y2={knob.y} />
      <circle class="knob" data-handle="rotate" cx={knob.x} cy={knob.y} r={points(handle) * 0.7} />
    {/if}
  {/if}
  {#each finds as { line, frame } (line.key)}
    <g transform={rotate(frame)}>
      <rect class="found" data-found x={line.box.left} y={line.box.top} width={line.box.right - line.box.left} height={line.box.bottom - line.box.top} />
    </g>
  {/each}
  {#each squiggles as { line, frame } (line.key)}
    <g transform={rotate(frame)}>
      <polyline
        class="squiggle"
        data-squiggle
        points={wave(line.box.left, line.box.right, line.box.bottom - points(1), points(4), points(1.5))}
      />
    </g>
  {/each}
  {#if edited}
    <g transform={rotate(edited)} data-text={edited.element}>
      <rect class="typed" x={edited.rect.x} y={edited.rect.y} width={edited.rect.width} height={edited.rect.height} />
      {#if text}
        {#each text.boxes as box}
          <rect class="letters" x={box.left} y={box.top} width={box.right - box.left} height={box.bottom - box.top} />
        {/each}
        {#if text.caret}
          {@const caret = text.caret}
          <!-- The key makes the caret anew when it moves, which restarts its blinking:
               a caret that was just moved is always seen. -->
          {#key `${caret.x}:${caret.top}`}
            <line class="caret" class:blinking data-caret x1={caret.x} y1={caret.top} x2={caret.x} y2={caret.bottom} />
          {/key}
        {/if}
      {/if}
    </g>
  {/if}
  {#each ghosts as ghost}
    <rect class="ghost" x={ghost.rect.x} y={ghost.rect.y} width={ghost.rect.width} height={ghost.rect.height} transform={rotate(ghost)} />
  {/each}
  {#if band}
    <rect class="band" data-band x={band.x} y={band.y} width={band.width} height={band.height} />
  {/if}
  {#if grid !== null}
    <g class="grid" data-grid={grid}>
      {#each gridLines(size.width, grid) as x}<line x1={x} y1="0" x2={x} y2={size.height} />{/each}
      {#each gridLines(size.height, grid) as y}<line x1="0" y1={y} x2={size.width} y2={y} />{/each}
    </g>
  {/if}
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
    stroke: var(--paper-accent);
    stroke-width: 1.5px;
    vector-effect: non-scaling-stroke;
  }
  .handle,
  .knob {
    fill: var(--paper);
    stroke: var(--paper-accent);
    stroke-width: 1.5px;
    vector-effect: non-scaling-stroke;
  }
  .padlock {
    fill: var(--paper);
    stroke: var(--paper-accent);
    stroke-width: 1.5;
    stroke-linejoin: round;
  }
  .padlock path {
    fill: none;
  }
  .stem {
    stroke: var(--paper-accent);
    stroke-width: 1px;
    vector-effect: non-scaling-stroke;
  }
  .ghost {
    fill: var(--paper-accent-soft);
    stroke: var(--paper-accent);
    stroke-width: 1px;
    stroke-dasharray: 4 3;
    vector-effect: non-scaling-stroke;
  }
  .band {
    fill: var(--paper-accent-soft);
    stroke: var(--paper-accent);
    stroke-width: 1px;
    vector-effect: non-scaling-stroke;
  }
  .typed {
    fill: none;
    stroke: var(--paper-accent);
    stroke-width: 1px;
    stroke-dasharray: 4 3;
    vector-effect: non-scaling-stroke;
  }
  .squiggle {
    fill: none;
    stroke: var(--paper-error);
    stroke-width: 1px;
    vector-effect: non-scaling-stroke;
  }
  .found {
    fill: var(--paper-found);
    mix-blend-mode: var(--paper-found-blend);
  }
  .letters {
    fill: var(--paper-accent-soft);
  }
  .caret {
    stroke: var(--paper-accent);
    stroke-width: 1.5px;
    vector-effect: non-scaling-stroke;
  }
  .caret.blinking {
    animation: blink 1.1s steps(1) infinite;
  }
  @keyframes blink {
    50% {
      opacity: 0;
    }
  }
  .grid line {
    stroke: var(--paper-accent);
    stroke-opacity: 0.25;
    stroke-width: 1px;
    vector-effect: non-scaling-stroke;
  }
  .guide {
    stroke: var(--paper-error);
    stroke-width: 1px;
    vector-effect: non-scaling-stroke;
  }
  .placeholder {
    fill: none;
    stroke: var(--paper-accent);
    stroke-width: 1px;
    stroke-dasharray: 5 4;
    vector-effect: non-scaling-stroke;
  }
  .placeholder-name {
    fill: var(--paper-accent);
    font-family: inherit;
  }
</style>
