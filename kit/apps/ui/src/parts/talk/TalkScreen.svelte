<!--
  A moment of a talk as large as fits, black around, with what is drawn over it: decker
  Talk's audience window, and the slides of the presenter's view.

  The slide itself is drawn by `Screen` (parts/slides/Screen.svelte: the picture, the
  transitions, the videos, the pointer); this component adds layers around it, in a box
  placed exactly over the slide: the ink (`InkLayer`), what the caller puts there (the
  presenter's pen and links, as `over`), and a black or white cover over everything.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Moment } from "../../slides/present";
  import type { Deck } from "../../talk/deck";
  import { pictureWidth } from "../../slides/width";
  import type { Cover } from "../../wire/Cover";
  import type { InkStroke } from "../../wire/InkStroke";
  import type { Pointer } from "../../wire/Pointer";
  import Screen from "../slides/Screen.svelte";
  import InkLayer from "./InkLayer.svelte";

  interface Props {
    deck: Deck;
    /** The moment to show; `null` for nothing yet. */
    moment: Moment | null;
    /** What covers it: on the audience's screen the slide is hidden by black or white. */
    cover?: Cover;
    /** The strokes drawn over it. */
    strokes?: readonly InkStroke[];
    /** Where the speaker points, drawn as a red dot. */
    pointer?: Pointer | null;
    /** Whether slides come in as their transitions say (the audience), or at once. */
    transitions?: boolean;
    /** The address a video of the slide plays from; `null` when it cannot. */
    videoAddress?: (source: string) => string | null;
    /** Whether it is a small view beside the slide shown (the next slide): its pictures are asked small. */
    small?: boolean;
    /** What is put over the slide, in the slide's box (the presenter's pen, the links). */
    over?: Snippet;
    /** A name for the test that finds it. */
    name: string;
  }
  let { deck, moment, cover = "Nothing", strokes = [], pointer = null, transitions = false, videoAddress, small = false, over, name }: Props =
    $props();

  let width = $state(0);
  let height = $state(0);
  // The slide's box, as `Screen` places it: as large as fits, in the middle.
  const scale = $derived(Math.min(width / deck.size.width, height / deck.size.height) || 0);
  const boxWidth = $derived(deck.size.width * scale);
  const boxHeight = $derived(deck.size.height * scale);
  /** The width of the pictures asked: whole ones for the slide shown, and for the audience. */
  const asked = $derived(small && boxWidth > 0 ? pictureWidth(boxWidth) : undefined);
  const slide = $derived(deck.slide(moment?.slide ?? null));
</script>

<div class="talk-screen" bind:clientWidth={width} bind:clientHeight={height} data-talk-screen={name} data-cover={cover}>
  <!-- Another width asks the pictures again: `key` makes the screen anew. A small view waits for
       its width (none is asked whole for it). -->
  {#key asked}
    {#if !small || asked}
      <Screen
        {name}
        present={(slide, click) => deck.present(slide, click, asked)}
        layers={(slide) => deck.layers(slide, asked)}
        {moment}
        {slide}
        size={deck.size}
        black={cover === "Black"}
        {pointer}
        {transitions}
        {videoAddress}
      />
    {/if}
  {/key}
  {#if cover === "Nothing" && moment}
    <div
      class="over"
      data-slide-box
      style:width="{boxWidth}px"
      style:height="{boxHeight}px"
      style:left="{(width - boxWidth) / 2}px"
      style:top="{(height - boxHeight) / 2}px"
    >
      <InkLayer {strokes} ratio={deck.size.height / deck.size.width} />
      {@render over?.()}
    </div>
  {/if}
  {#if cover === "White"}
    <div class="white" data-white></div>
  {/if}
</div>

<style>
  .talk-screen {
    position: relative;
    width: 100%;
    height: 100%;
  }
  /* Exactly over the slide, so a point of the ink is the same place on any screen. */
  .over {
    position: absolute;
  }
  /* The white screen: the projector lights the board under it. */
  .white {
    position: absolute;
    inset: 0;
    background: var(--whiteboard);
  }
</style>
