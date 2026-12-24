<!--
  The videos of a slide at a click, playing over their place, when `videoAddress` gives an
  address for their file (inside the app, or from `decker serve`); elsewhere the slide's
  own picture of them stays. A video that a build moves goes with it: it is animated
  through the same instants as the picture under it (slides/timeline.ts).
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { videosAt } from "../../slides/present";
  import { placedAt, playingOf } from "../../slides/timeline";
  import type { Size } from "../../wire/Size";
  import type { Slide } from "../../wire/Slide";

  interface Props {
    slide: Slide;
    /** The click the slide is shown at. */
    click: number;
    /** The size of the slides, in points. */
    size: Size;
    /** The pixels of a point of the slide. */
    scale: number;
    /** Whether going on by one click plays its builds. */
    plays: boolean;
    /** The address a video file can be played from; `null` when it cannot. */
    videoAddress: (source: string) => string | null;
  }
  let { slide, click, size, scale, plays, videoAddress }: Props = $props();

  const videos = $derived(videosAt(slide, click));
  /** The page's element of each video, by the number of the element of the slide. */
  const nodes: Record<number, HTMLVideoElement> = $state({});
  let shown = untrack(() => click);
  let playing: Animation[] = [];

  $effect(() => {
    const now = click;
    playing.forEach((animation) => animation.cancel());
    playing = [];
    const goesOn = now === shown + 1;
    shown = now;
    if (!goesOn || !untrack(() => plays)) return;
    const { seconds, frames } = playingOf(slide, now);
    for (const [element, instants] of frames) {
      const node = untrack(() => nodes[element]);
      const through = instants.map((frame) => ({ ...placedAt(frame.appearance, size) }));
      if (node) playing.push(node.animate(through, { duration: seconds * 1000, fill: "backwards" }));
    }
  });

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
</script>

{#each videos as showing (showing.element)}
  {@const address = videoAddress(showing.video.source)}
  {#if address}
    <!-- svelte-ignore a11y_media_has_caption -->
    <video
      bind:this={nodes[showing.element]}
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

<style>
  video {
    position: absolute;
    object-fit: contain;
  }
</style>
