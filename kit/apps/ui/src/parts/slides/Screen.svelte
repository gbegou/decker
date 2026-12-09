<!--
  A moment of a presentation (a slide at a click) as large as fits, black around: the
  audience's window of decker Talk, and the slide shown in the presenter's.

  The page of the moment is asked by `present` (the session typesets one page a click).
  With `transitions`, a slide that comes in fades over the old one when its transition
  says so (`comingOf` in slides/present.ts); a click on the same slide shows at once.
  The videos of the slide play over their place, when `videoAddress` gives an address
  for their file (inside the app); elsewhere the slide's own picture of them stays.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import { comingOf, videosAt, type Moment } from "../../slides/present";
  import type { PageView } from "../../wire/PageView";
  import type { Size } from "../../wire/Size";
  import type { Slide } from "../../wire/Slide";
  import type { SlideId } from "../../wire/SlideId";
  import { say } from "../../words/words";

  interface Props {
    /** Asks the page of a slide at a click. */
    present: (slide: SlideId, click: number) => Promise<PageView | null>;
    /** The moment to show; `null` for nothing yet. */
    moment: Moment | null;
    /** The slide of the moment, for how it comes in and its videos. */
    slide: Slide | null;
    /** The size of the slides, in points. */
    size: Size;
    /** Whether the screen is black instead. */
    black?: boolean;
    /** Whether slides come in as their transitions say (the audience), or at once. */
    transitions?: boolean;
    /** The address a video file can be played from; `null` when it cannot. */
    videoAddress?: (source: string) => string | null;
    /** A name for the test that finds it. */
    name: string;
  }
  let { present, moment, slide, size, black = false, transitions = false, videoAddress = () => null, name }: Props = $props();

  /** A picture shown: the moment it is of, its address, and how long it takes to come in. */
  interface Layer {
    moment: Moment;
    address: string;
    seconds: number;
  }
  /** The pictures shown, the last on top; those under it go once it has come in. */
  let layers: Layer[] = $state([]);
  let width = $state(0);
  let height = $state(0);

  /** How much the slide is scaled to fit. */
  const scale = $derived(Math.min(width / size.width, height / size.height) || 0);
  const top = $derived(layers.at(-1) ?? null);
  const videos = $derived(top && slide?.id === top.moment.slide ? videosAt(slide, top.moment.click) : []);

  // The page of a moment is asked whenever the moment changes. An answer that comes
  // after another moment was asked is dropped.
  $effect(() => {
    const asked = moment;
    if (!asked) return;
    void present(asked.slide, asked.click).then((page) => {
      if (asked !== moment || !page) return;
      put(asked, URL.createObjectURL(new Blob([page.svg], { type: "image/svg+xml" })));
    });
  });

  /** Shows a picture: at once, or fading in over the one before when a slide comes in. */
  function put(shown: Moment, address: string): void {
    const before = layers.at(-1);
    const coming = transitions && before && before.moment.slide !== shown.slide ? comingOf(slide) : null;
    if (coming?.effect === "fade") {
      layers = [...layers, { moment: shown, address, seconds: coming.seconds }];
    } else {
      layers.forEach((layer) => URL.revokeObjectURL(layer.address));
      layers = [{ moment: shown, address, seconds: 0 }];
    }
  }

  /** Once a picture has come in, those under it are given back. */
  function cameIn(layer: Layer): void {
    const at = layers.indexOf(layer);
    if (at <= 0) return;
    layers.slice(0, at).forEach((under) => URL.revokeObjectURL(under.address));
    layers = layers.slice(at);
  }

  onDestroy(() => layers.forEach((layer) => URL.revokeObjectURL(layer.address)));
</script>

<div
  class="screen"
  bind:clientWidth={width}
  bind:clientHeight={height}
  data-screen={name}
  data-moment={top ? `${top.moment.slide}:${top.moment.click}` : ""}
  data-black={black}
>
  {#if !black && top}
    <div class="slide" style:width="{size.width * scale}px" style:height="{size.height * scale}px">
      {#each layers as layer (layer.address)}
        <img
          src={layer.address}
          alt={say("present.where", { slide: layer.moment.slide, click: layer.moment.click })}
          draggable="false"
          class:fading={layer.seconds > 0}
          style:animation-duration="{layer.seconds}s"
          onanimationend={() => cameIn(layer)}
        />
      {/each}
      {#each videos as showing (showing.element)}
        {@const address = videoAddress(showing.video.source)}
        {#if address}
          <!-- svelte-ignore a11y_media_has_caption -->
          <video
            src={address}
            poster={showing.video.poster ? (videoAddress(showing.video.poster) ?? undefined) : undefined}
            autoplay={showing.video.play === "WhenShown"}
            controls={showing.video.play === "OnClick"}
            loop={showing.video.looping}
            muted={!showing.video.sound}
            style:left="{showing.rect.x * scale}px"
            style:top="{showing.rect.y * scale}px"
            style:width="{showing.rect.width * scale}px"
            style:height="{showing.rect.height * scale}px"
          ></video>
        {/if}
      {/each}
    </div>
  {/if}
</div>

<style>
  /* The screen of a projector: black around the slide, whatever the theme of the app. */
  .screen {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--screen);
    overflow: hidden;
  }
  .slide {
    position: relative;
    flex: none;
  }
  img,
  video {
    position: absolute;
  }
  img {
    inset: 0;
    width: 100%;
    height: 100%;
  }
  video {
    object-fit: contain;
  }
  /* A slide that comes in with a fade, over the one before. */
  img.fading {
    animation-name: fade-in;
    animation-timing-function: ease-in-out;
    animation-fill-mode: both;
  }
  @keyframes fade-in {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }
</style>
