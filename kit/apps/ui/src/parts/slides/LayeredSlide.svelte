<!--
  A slide with builds at a click, drawn in layers: a picture of what does not change, and
  the pictures of each element that does, put where the element is at that click.

  Going on by one click plays its builds (when `plays` says so): every picture is animated
  by the browser (Web Animations) through the instants worked out by `playingOf`
  (slides/timeline.ts). Any other change of click (back, a jump) shows the slide as it is
  at that click, at once; so does a click while another still plays, which ends it.

  The pictures of an element whose colors, size or parts change fade one into the other.
  All of them are kept in the page, those not shown see-through, so that the browser has
  them ready.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { pictureAt, type HeldLayer, type HeldLayers } from "../../slides/layers";
  import { appearanceAt, playingOf, REVEAL_SECONDS, transformTo, type Frame, type Appearance } from "../../slides/timeline";
  import type { ElementId } from "../../wire/ElementId";
  import type { Slide } from "../../wire/Slide";

  interface Props {
    /** The slide, for where its elements are. */
    slide: Slide;
    held: HeldLayers;
    /** The click it is shown at. */
    click: number;
    /** The pixels of a point of the slide. */
    scale: number;
    /** Whether going on by one click plays its builds. */
    plays: boolean;
  }
  let { slide, held, click, scale, plays }: Props = $props();

  let box: HTMLDivElement | undefined = $state();
  /** The click shown before, to tell going on from going back. */
  let shown = untrack(() => click);
  /** What still plays. */
  let playing: Animation[] = [];

  /** The appearance of the element of a layer at the click; `null` for a picture of the whole slide. */
  function appearanceOf(element: ElementId | null): Appearance | null {
    const found = slide.elements.find((one) => one.id === element);
    return found ? appearanceAt(found, click) : null;
  }

  $effect(() => {
    const now = click;
    playing.forEach((animation) => animation.cancel());
    playing = [];
    const goesOn = now === shown + 1;
    shown = now;
    // The page already shows the click (Svelte changed it before this runs), and nothing
    // was painted since: what plays starts from the appearance before.
    if (goesOn && untrack(() => plays)) untrack(() => play(now));
  });

  /** Plays a click: each layer goes from what it was to what the page now shows. */
  function play(now: number): void {
    const { seconds, frames } = playingOf(slide, now);
    held.layers.forEach((layer, rank) => {
      const node = box?.children[rank];
      if (!node) return;
      const own = layer.element === null ? still(layer, now) : frames.get(layer.element);
      if (own) animate(node, layer, now, own, layer.element === null ? REVEAL_SECONDS : seconds);
    });
  }

  /** The instants of a picture of the whole slide: it only changes when the notes do. */
  function still(layer: HeldLayer, now: number): Frame[] | undefined {
    if (pictureAt(layer.pictures, now) === pictureAt(layer.pictures, now - 1)) return undefined;
    const appearance: Appearance = { rect: { x: 0, y: 0, width: 0, height: 0 }, rotation: 0, opacity: 1, fill: null, color: null };
    return [0, 1].map((mixed) => ({ appearance, mixed }));
  }

  /** Animates the pictures of a layer through its instants. */
  function animate(node: Element, layer: HeldLayer, now: number, frames: Frame[], seconds: number): void {
    const timing = { duration: seconds * 1000, fill: "backwards" as const };
    playing.push(node.animate(frames.map((frame) => ({ opacity: frame.appearance.opacity })), timing));
    const [after, before] = [pictureAt(layer.pictures, now), pictureAt(layer.pictures, now - 1)];
    for (const rank of new Set([before, after])) {
      const picture = layer.pictures[rank];
      const image = node.children[rank];
      if (!picture || !image) continue;
      const there = (frame: Frame) => (before === after ? 1 : rank === after ? frame.mixed : 1 - frame.mixed);
      const place = (frame: Frame) => (layer.element === null ? {} : { transform: transformTo(frame.appearance, picture, scale) });
      playing.push(image.animate(frames.map((frame) => ({ opacity: there(frame), ...place(frame) })), timing));
    }
  }
</script>

<div class="layers" bind:this={box} data-layers={click}>
  {#each held.layers as layer, rank (rank)}
    {@const appearance = appearanceOf(layer.element)}
    {@const at = pictureAt(layer.pictures, click)}
    <div class="layer" data-layer-element={layer.element ?? ""} style:opacity={appearance?.opacity ?? 1}>
      {#each layer.pictures as picture, index (index)}
        {@const width = (picture.width + 2 * layer.margin) * scale}
        {@const height = (picture.height + 2 * layer.margin) * scale}
        <img
          src={picture.address}
          alt=""
          draggable="false"
          style:width="{width}px"
          style:height="{height}px"
          style:left="{appearance ? -width / 2 : 0}px"
          style:top="{appearance ? -height / 2 : 0}px"
          style:transform={appearance ? transformTo(appearance, picture, scale) : undefined}
          style:opacity={index === at ? 1 : 0}
        />
      {/each}
    </div>
  {/each}
</div>

<style>
  .layers {
    position: absolute;
    inset: 0;
  }
  /* A layer blends its pictures together before it is laid over those under it, so that
     one fading into the other is never see-through on the way. */
  .layer {
    position: absolute;
    inset: 0;
    isolation: isolate;
  }
  img {
    position: absolute;
    max-width: none;
    mix-blend-mode: plus-lighter;
  }
</style>
