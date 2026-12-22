<!--
  The ink of a slide: the strokes of the pen and the highlighter, as an SVG picture over the
  whole slide. The lines are made by `inkLines` (talk/ink.ts); this only draws them. The
  picture is `INK_UNIT` wide and as high as the slide's shape says, stretched to the slide's
  box, so a stroke lands at the same place on any screen.
-->
<script lang="ts">
  import { INK_UNIT, inkLines } from "../../talk/ink";
  import type { InkStroke } from "../../wire/InkStroke";

  interface Props {
    strokes: readonly InkStroke[];
    /** The slide's height divided by its width. */
    ratio: number;
  }
  let { strokes, ratio }: Props = $props();

  const lines = $derived(strokes.flatMap((stroke) => inkLines(stroke, ratio)));
</script>

<svg class="ink" viewBox="0 0 {INK_UNIT} {INK_UNIT * ratio}" preserveAspectRatio="none" data-ink={strokes.length} aria-hidden="true">
  {#each lines as line}
    <path
      d={line.d}
      fill="none"
      stroke={line.color}
      stroke-width={line.width}
      stroke-opacity={line.opacity}
      stroke-linecap={line.square ? "butt" : "round"}
      stroke-linejoin="round"
      class:highlight={line.opacity < 1}
    />
  {/each}
</svg>

<style>
  .ink {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    overflow: visible;
  }
  /* A highlighter darkens what is under it, as a real one does, and does not hide it. */
  .highlight {
    mix-blend-mode: multiply;
  }
</style>
