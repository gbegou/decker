<!--
  The slides presented, in a row of small pictures with their numbers: a click goes to
  a slide (decker Talk). Only the slides of the talk are in it: the others are not presented. The
  slide shown is marked, and kept in view.
-->
<script lang="ts">
  import type { Deck } from "../../talk/deck";
  import { SlideImages } from "../../slides/pages";
  import { pictureWidth } from "../../slides/width";
  import type { SlideId } from "../../wire/SlideId";
  import { onDestroy } from "svelte";
  import { say } from "../../words/words";

  interface Props {
    /** What is presented: its pictures and the size of its slides. */
    deck: Deck;
    /** The slides presented, in order. */
    slides: SlideId[];
    /** The slide shown. */
    current: SlideId | null;
    /** Goes to a slide. */
    onchoose: (slide: SlideId) => void;
  }
  let { deck, slides, current, onchoose }: Props = $props();

  const images = new SlideImages();
  onDestroy(() => images.clear());

  /** How wide a slide is in the strip, in pixels; 0 until it is laid out. */
  let shown = $state(0);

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
    {@const page = shown > 0 ? deck.thumbnail(slide, pictureWidth(shown)) : undefined}
    <button
      type="button"
      bind:clientWidth={shown}
      class:current={slide === current}
      data-strip-slide={rank + 1}
      data-tip={say("talk.goTo", { number: rank + 1 })}
      onmousedown={(event) => event.preventDefault()}
      onclick={() => onchoose(slide)}
      use:shownInView={slide === current}
      style:aspect-ratio="{deck.size.width} / {deck.size.height}"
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
    gap: 12px;
    overflow-x: auto;
    box-sizing: border-box;
    padding: 10px 12px;
    height: 100%;
    align-items: stretch;
  }
  button {
    flex: none;
    position: relative;
    height: 100%;
    padding: 0;
    border: 0;
    border-radius: 2px;
    background: var(--paper);
    box-shadow: 0 0 0 1px var(--line-button);
  }
  button.current {
    box-shadow: 0 0 0 3px var(--accent);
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
    bottom: 4px;
    padding: 0 5px;
    border-radius: var(--radius-small);
    background: var(--surface);
    color: var(--ink);
    font-size: var(--text-tiny);
    line-height: 16px;
  }
</style>
