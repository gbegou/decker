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
    /** What is put over the slide, in the slide's box (the presenter's pen, the links). */
    over?: Snippet;
    /** Told whether the moment can be drawn (see `Screen`): the speaker's view says so, the audience's never does. */
    ondrawn?: (drawn: boolean) => void;
    /** A name for the test that finds it. */
    name: string;
  }
  let { deck, moment, cover = "Nothing", strokes = [], pointer = null, transitions = false, videoAddress, over, ondrawn, name }: Props =
    $props();

  let width = $state(0);
  let height = $state(0);
  // The slide's box, as `Screen` places it: as large as fits, in the middle.
  const scale = $derived(Math.min(width / deck.size.width, height / deck.size.height) || 0);
  const boxWidth = $derived(deck.size.width * scale);
  const boxHeight = $derived(deck.size.height * scale);
  const slide = $derived(deck.slide(moment?.slide ?? null));
</script>

<div class="talk-screen" bind:clientWidth={width} bind:clientHeight={height} data-talk-screen={name} data-cover={cover}>
  <Screen
    {name}
    present={(slide, click, width) => deck.present(slide, click, width)}
    layers={(slide, width) => deck.layers(slide, width)}
    {moment}
    {slide}
    size={deck.size}
    black={cover === "Black"}
    {pointer}
    {transitions}
    {videoAddress}
    {ondrawn}
  />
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
