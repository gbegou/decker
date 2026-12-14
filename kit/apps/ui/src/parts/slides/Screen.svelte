<!--
  A moment of a presentation (a slide at a click) as large as fits, black around: the
  audience's window of decker Talk, and the slide shown in the presenter's.

  The page of the moment is asked by `present` (the session typesets one page a click).
  With `transitions`, a slide that comes in fades over the old one, or pushes it out to
  the left, as its transition says (`comingOf` in slides/present.ts); the next click on
  the same slide fades in for as long as its builds take (`clickComingOf`). Without,
  everything shows at once.
  The videos of the slide play over their place, when `videoAddress` gives an address
  for their file (inside the app); elsewhere the slide's own picture of them stays.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import { clickComingOf, comingOf, videosAt, type Coming, type Moment } from "../../slides/present";
  import type { PageView } from "../../wire/PageView";
  import type { Pointer } from "../../wire/Pointer";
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
    /** Where the speaker points, drawn as a red dot; `null` for no dot. */
    pointer?: Pointer | null;
    /** A name for the test that finds it. */
    name: string;
  }
  let { present, moment, slide, size, black = false, transitions = false, videoAddress = () => null, pointer = null, name }: Props = $props();

  /**
   * Plays a video that the web view refuses to stream from its address. WebKitGTK (the
   * web view of Linux) cannot play from the custom address Tauri gives the files of the
   * computer (`asset://`): its media element ends with "source not supported", though
   * the file is served. The file is then fetched whole and played from memory.
   */
  function fallbackToMemory(video: HTMLVideoElement): { destroy: () => void } {
    let made: string | null = null;
    const onError = async () => {
      if (made !== null || !video.src || video.src.startsWith("blob:")) return;
      try {
        made = URL.createObjectURL(await (await fetch(video.src)).blob());
        video.src = made;
      } catch {
        // The video stays as it is: not played.
      }
    };
    video.addEventListener("error", onError);
    return {
      destroy: () => {
        video.removeEventListener("error", onError);
        if (made !== null) URL.revokeObjectURL(made);
      },
    };
  }

  /** A picture shown: the moment it is of, its address, and how it comes in. */
  interface Layer {
    moment: Moment;
    address: string;
    seconds: number;
    effect: Coming["effect"];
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

  /** How a moment comes in after the one shown: by its slide's transition, or its click's builds. */
  function comingAfter(before: Layer | undefined, shown: Moment): Coming {
    if (!transitions || !before) return { effect: "cut", seconds: 0 };
    if (before.moment.slide !== shown.slide) return comingOf(slide);
    // Going back, or jumping over clicks, shows at once.
    return shown.click === before.moment.click + 1 ? clickComingOf(slide, shown.click) : { effect: "cut", seconds: 0 };
  }

  /** Shows a picture: at once, or coming in over the one before. */
  function put(shown: Moment, address: string): void {
    const coming = comingAfter(layers.at(-1), shown);
    if (coming.effect !== "cut") {
      layers = [...layers, { moment: shown, address, seconds: coming.seconds, effect: coming.effect }];
    } else {
      layers.forEach((layer) => URL.revokeObjectURL(layer.address));
      layers = [{ moment: shown, address, seconds: 0, effect: "cut" }];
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
    <div class="slide" data-slide style:width="{size.width * scale}px" style:height="{size.height * scale}px">
      {#each layers as layer, rank (layer.address)}
        <!-- Under a picture that pushes, the one before leaves to the left as long. -->
        {@const leaving = top.effect === "push" && rank < layers.length - 1}
        <img
          src={layer.address}
          alt={say("present.where", { slide: layer.moment.slide, click: layer.moment.click })}
          draggable="false"
          data-coming={layer.effect}
          class:fading={layer.effect === "fade"}
          class:pushing={layer.effect === "push"}
          class:leaving
          style:animation-duration="{leaving ? top.seconds : layer.seconds}s"
          onanimationend={() => cameIn(layer)}
        />
      {/each}
      {#each videos as showing (showing.element)}
        {@const address = videoAddress(showing.video.source)}
        {#if address}
          <!-- svelte-ignore a11y_media_has_caption -->
          <video
            use:fallbackToMemory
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
            style:transform={showing.rotation === 0 ? undefined : `rotate(${showing.rotation}deg)`}
          ></video>
        {/if}
      {/each}
      {#if pointer}
        <span class="pointer" data-pointer style:left="{pointer.x / 10}%" style:top="{pointer.y / 10}%"></span>
      {/if}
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
    /* A slide pushed out, or pushing in, is not seen beside the screen's slide. */
    overflow: hidden;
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
  /* A slide that comes in pushing the one before out to the left. */
  img.pushing,
  img.leaving {
    animation-timing-function: ease-in-out;
    animation-fill-mode: both;
  }
  img.pushing {
    animation-name: push-in;
  }
  img.leaving {
    animation-name: push-out;
  }
  /* The speaker's pointer: a red dot, as a laser's, centred on the place pointed at. */
  .pointer {
    position: absolute;
    width: 14px;
    height: 14px;
    margin: -7px 0 0 -7px;
    border-radius: 50%;
    background: var(--pointer);
    box-shadow: 0 0 8px 3px var(--pointer-glow);
    pointer-events: none;
  }
  @keyframes push-in {
    from {
      transform: translateX(100%);
    }
    to {
      transform: translateX(0);
    }
  }
  @keyframes push-out {
    from {
      transform: translateX(0);
    }
    to {
      transform: translateX(-100%);
    }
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
