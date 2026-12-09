<!--
  The slides presented, in a row of small pictures with their numbers: a click goes to
  a slide (decker Talk). Only the slides of the talk are in it: the others are not presented. The
  slide shown is marked, and kept in view.
-->
<script lang="ts">
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { SlideImages } from "../../slides/pages";
  import type { SlideId } from "../../wire/SlideId";
  import { onDestroy } from "svelte";
  import { say } from "../../words/words";

  interface Props {
    presentation: OpenPresentation;
    /** The slides presented, in order. */
    slides: SlideId[];
    /** The slide shown. */
    current: SlideId | null;
    /** Goes to a slide. */
    onchoose: (slide: SlideId) => void;
  }
  let { presentation, slides, current, onchoose }: Props = $props();

  const images = new SlideImages();
  onDestroy(() => images.clear());

  /** Keeps the slide shown in view as the talk goes on. */
  function shownInView(item: HTMLElement, shown: boolean): { update: (shown: boolean) => void } {
    const keep = (now: boolean) => {
      if (now) item.scrollIntoView?.({ block: "nearest", inline: "nearest" });
    };
    keep(shown);
    return { update: keep };
  }
</script>

<nav class="strip" aria-label={say("talk.strip")}>
  {#each slides as slide, rank (slide)}
    {@const page = presentation.pages.get(slide)}
    <button
      type="button"
      class:current={slide === current}
      data-strip-slide={rank + 1}
      title={say("talk.goTo", { number: rank + 1 })}
      onmousedown={(event) => event.preventDefault()}
      onclick={() => onchoose(slide)}
      use:shownInView={slide === current}
      style:aspect-ratio="{presentation.size.width} / {presentation.size.height}"
    >
      {#if page}
        <img src={images.of(slide, page)} alt="" draggable="false" />
      {/if}
      <span>{rank + 1}</span>
    </button>
  {/each}
</nav>

<style>
  .strip {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    padding: 8px;
    height: 100%;
    align-items: stretch;
  }
  button {
    flex: none;
    position: relative;
    height: 100%;
    padding: 0;
    border: 2px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    cursor: pointer;
    overflow: hidden;
  }
  button.current {
    border-color: var(--accent);
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
  }
  span {
    position: absolute;
    left: 4px;
    bottom: 2px;
    padding: 0 4px;
    border-radius: 3px;
    background: var(--panel);
    color: var(--ink);
    font-size: 11px;
  }
</style>
