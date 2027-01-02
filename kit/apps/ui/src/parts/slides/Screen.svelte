<!--
  A moment of a presentation (a slide at a click) as large as fits, black around: the
  audience's window of decker Talk, the slides of the presenter's, Stage's present mode and
  the preview of its builds.

  A slide with builds is drawn in layers (`LayeredSlide`), asked once for the slide with
  `layers`: going on by one click then plays its builds, going back shows it as it was. Any
  other slide, and a page of a PDF, is one picture, asked with `present`. Both are asked for the
  width the slide has here (slides/width.ts), and again when that changes: what is shown stays
  until the new pictures come.
  With `transitions`, a slide that comes in fades over the old one, or pushes it out to
  the left, as its transition says (`comingOf` in slides/present.ts), and builds play.
  Without, everything shows at once; so it does when the system is asked for less motion.
  The videos of the slide play over their place (`SlideVideos`).
-->
<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import { drawable, hold, release, type HeldLayers } from "../../slides/layers";
  import { clicksOf, comingOf, type Coming, type Moment } from "../../slides/present";
  import { pictureWidth } from "../../slides/width";
  import type { PageView } from "../../wire/PageView";
  import type { Pointer } from "../../wire/Pointer";
  import type { Size } from "../../wire/Size";
  import type { Slide } from "../../wire/Slide";
  import type { SlideId } from "../../wire/SlideId";
  import type { SlideLayers } from "../../wire/SlideLayers";
  import { say } from "../../words/words";
  import LayeredSlide from "./LayeredSlide.svelte";
  import SlideVideos from "./SlideVideos.svelte";

  interface Props {
    /** Asks the page of a slide at a click, for a view `width` pixels wide. */
    present: (slide: SlideId, click: number, width: number) => Promise<PageView | null>;
    /** Asks the layers of a slide with builds, for a view `width` pixels wide; `null` when it has none. */
    layers?: (slide: SlideId, width: number) => Promise<SlideLayers | null>;
    /** The moment to show; `null` for nothing yet. */
    moment: Moment | null;
    /** The slide of the moment, for its builds, how it comes in and its videos. */
    slide: Slide | null;
    /** The size of the slides, in points. */
    size: Size;
    /** Whether the screen is black instead. */
    black?: boolean;
    /** Whether slides come in as their transitions say and builds play (the audience), or at once. */
    transitions?: boolean;
    /** The address a video file can be played from; `null` when it cannot. */
    videoAddress?: (source: string) => string | null;
    /** Where the speaker points, drawn as a red dot; `null` for no dot. */
    pointer?: Pointer | null;
    /**
     * Told whether the moment wanted can be drawn: `false` when its question came back with nothing (Typst refuses
     * the slide), and the slide before stays. `true` again as soon as something is asked.
     */
    ondrawn?: (drawn: boolean) => void;
    /** A name for the test that finds it. */
    name: string;
  }
  let {
    present,
    layers = async () => null,
    moment,
    slide,
    size,
    black = false,
    transitions = false,
    videoAddress = () => null,
    pointer = null,
    ondrawn = () => undefined,
    name,
  }: Props = $props();

  /** A slide shown: its moment, its picture or its layers, and how it comes in. */
  interface Sheet {
    /** A number of its own, for the page to tell it from the others. */
    key: number;
    moment: Moment;
    /** The slide its layers are of, as it was when they were asked; `null` for a picture or a PDF. */
    slide: Slide | null;
    /** The address of its picture, or its layers. */
    drawn: string | HeldLayers;
    /** The width its pictures were asked for. */
    wide: number;
    coming: Coming;
  }
  /** The slides shown, the last on top; those under it go once it has come in. */
  let sheets: Sheet[] = $state.raw([]);
  let lastKey = 0;
  let width = $state(0);
  let height = $state(0);

  /** How much the slide is scaled to fit. */
  const scale = $derived(Math.min(width / size.width, height / size.height) || 0);
  /** The width of the pictures asked; 0 while the slide has no size yet, and nothing is asked. */
  const wide = $derived(scale > 0 ? pictureWidth(size.width * scale) : 0);
  const top = $derived(sheets.at(-1) ?? null);
  /** Whether what changes is animated: not when the person asked their system for less motion. */
  const moves = $derived(transitions && !matchMedia("(prefers-reduced-motion: reduce)").matches);

  // The slide and the click wanted, as numbers: the audience's window gets a new `moment` with each move of
  // the laser. Followed as an object, it would ask the picture again at each move and drop the answer to the
  // move before, and the audience would stay on the slide before for as long as the laser moves.
  const wantedSlide = $derived(moment?.slide ?? null);
  const wantedClick = $derived(moment?.click ?? 0);
  /** How many times something was asked, and which of these times what is shown answers. */
  let lastAsk = 0;
  let shownAsk = 0;

  // What a moment needs is asked whenever it changes, and when its slide does. An answer is dropped when
  // another moment, or another width, is wanted by then, and when a later question was answered before it: the
  // pictures of a slide can come in another order than they were asked, and the older one may be of the slide
  // before an edit. A click of the slide shown in layers asks nothing.
  $effect(() => {
    if (wantedSlide === null || wide === 0) return;
    const [asked, width] = [{ slide: wantedSlide, click: wantedClick }, wide];
    const of = slide?.id === asked.slide ? slide : null;
    const ask = ++lastAsk;
    const now = untrack(() => top);
    if (now && of && now.slide === of && now.wide === width && typeof now.drawn !== "string") {
      shownAsk = ask;
      sheets = [...untrack(() => sheets).slice(0, -1), { ...now, moment: asked }];
      ondrawn(true);
      return;
    }
    ondrawn(true);
    // A question that fails is as one without an answer: why it failed is in the log (diagnosis/calls.ts).
    void drawing(asked, of, width).catch(() => null).then((drawn) => {
      const wanted = asked.slide === wantedSlide && asked.click === wantedClick && width === wide;
      if (!drawn) {
        if (wanted && ask === lastAsk) ondrawn(false);
        return;
      }
      if (wanted && ask > shownAsk) {
        shownAsk = ask;
        put(asked, of, drawn, width);
      } else giveBack(drawn);
    });
  });

  /** Draws a moment: the layers of a slide with builds, the picture of any other. */
  async function drawing(asked: Moment, of: Slide | null, width: number): Promise<Sheet["drawn"] | null> {
    const found = of && clicksOf(of) > 0 ? await layers(asked.slide, width) : null;
    if (found) {
      const held = hold(found);
      await drawable(held);
      return held;
    }
    const page = await present(asked.slide, asked.click, width);
    return page ? URL.createObjectURL(new Blob([page.svg], { type: "image/svg+xml" })) : null;
  }

  /** Shows a slide drawn: at once, or coming in over the one before. */
  function put(shown: Moment, of: Slide | null, drawn: Sheet["drawn"], wide: number): void {
    const before = sheets.at(-1);
    const comes = moves && before && before.moment.slide !== shown.slide;
    const coming: Coming = comes ? comingOf(slide) : { effect: "cut", seconds: 0 };
    const sheet = { key: ++lastKey, moment: shown, slide: of, drawn, wide, coming };
    if (coming.effect === "cut") {
      sheets.forEach((under) => giveBack(under.drawn));
      sheets = [sheet];
    } else {
      sheets = [...sheets, sheet];
    }
  }

  /** Once a slide has come in, those under it are given back. */
  function cameIn(sheet: Sheet): void {
    const at = sheets.findIndex((one) => one.key === sheet.key);
    if (at <= 0) return;
    sheets.slice(0, at).forEach((under) => giveBack(under.drawn));
    sheets = sheets.slice(at);
  }

  /** Gives back the addresses of what is no longer shown. */
  function giveBack(drawn: Sheet["drawn"]): void {
    if (typeof drawn === "string") URL.revokeObjectURL(drawn);
    else release(drawn);
  }

  onDestroy(() => sheets.forEach((sheet) => giveBack(sheet.drawn)));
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
      {#each sheets as sheet, rank (sheet.key)}
        <!-- Under a slide that pushes, the one before leaves to the left as long. -->
        {@const leaving = top.coming.effect === "push" && rank < sheets.length - 1}
        <div
          class="sheet"
          role="img"
          aria-label={say("present.where", { slide: sheet.moment.slide, click: sheet.moment.click })}
          data-coming={sheet.coming.effect}
          class:fading={sheet.coming.effect === "fade"}
          class:pushing={sheet.coming.effect === "push"}
          class:leaving
          style:animation-duration="{leaving ? top.coming.seconds : sheet.coming.seconds}s"
          onanimationend={() => cameIn(sheet)}
        >
          {#if typeof sheet.drawn === "string"}
            <img src={sheet.drawn} alt="" draggable="false" />
          {:else if sheet.slide}
            <LayeredSlide slide={sheet.slide} held={sheet.drawn} click={sheet.moment.click} {scale} plays={moves} />
          {/if}
        </div>
      {/each}
      {#if slide && slide.id === top.moment.slide}
        {#key slide.id}
          <SlideVideos {slide} click={top.moment.click} {size} {scale} plays={moves} {videoAddress} />
        {/key}
      {/if}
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
  /* A slide without a background of its own is on white paper, as in the PDF. The paper is a pixel smaller than the
     picture on each side: where that ends within a pixel, a white line would show beside a dark slide. */
  .sheet {
    position: absolute;
    inset: 0;
    background: linear-gradient(var(--paper), var(--paper)) center / calc(100% - 2px) calc(100% - 2px) no-repeat;
  }
  img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  /* A slide that comes in with a fade, over the one before. */
  .sheet.fading {
    animation-name: fade-in;
    animation-timing-function: ease-in-out;
    animation-fill-mode: both;
  }
  /* A slide that comes in pushing the one before out to the left. */
  .sheet.pushing,
  .sheet.leaving {
    animation-timing-function: ease-in-out;
    animation-fill-mode: both;
  }
  .sheet.pushing {
    animation-name: push-in;
  }
  .sheet.leaving {
    animation-name: push-out;
  }
  /* The speaker's pointer: a red dot, as a laser's, centered on the place pointed at. */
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
