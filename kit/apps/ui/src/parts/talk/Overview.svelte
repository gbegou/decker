<!--
  Every slide of the talk at once, in a grid, to jump to any of them (Tab or O, or the
  Overview button): what the slide sorter of other presenting programs offers. A click goes
  to a slide and closes the grid; Escape closes it.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import { SlideImages } from "../../slides/pages";
  import type { Deck } from "../../talk/deck";
  import type { SlideId } from "../../wire/SlideId";
  import { say } from "../../words/words";

  interface Props {
    deck: Deck;
    /** The slides presented, in order. */
    slides: SlideId[];
    /** The slide shown. */
    current: SlideId | null;
    /** Goes to a slide. */
    onchoose: (slide: SlideId) => void;
    /** Closes the grid. */
    onclose: () => void;
  }
  let { deck, slides, current, onchoose, onclose }: Props = $props();

  const images = new SlideImages();
  onDestroy(() => images.clear());

  /** Puts the slide shown in view, and takes the keyboard for Escape. */
  function shownInView(item: HTMLElement, shown: boolean): void {
    if (shown) {
      item.scrollIntoView?.({ block: "nearest" });
      item.focus();
    }
  }
</script>

<div
  class="overview"
  role="dialog"
  aria-label={say("talkOverview")}
  data-overview
  tabindex="-1"
  onkeydown={(event) => {
    if (event.key === "Escape") {
      event.stopPropagation();
      onclose();
    }
  }}
>
  <div class="grid">
    {#each slides as slide, rank (slide)}
      {@const page = deck.thumbnail(slide)}
      <button
        type="button"
        class:current={slide === current}
        data-overview-slide={rank + 1}
        title={say("talk.goTo", { number: rank + 1 })}
        style:aspect-ratio="{deck.size.width} / {deck.size.height}"
        use:shownInView={slide === current}
        onclick={() => onchoose(slide)}
      >
        {#if page}<img src={images.of(slide, page)} alt="" draggable="false" />{/if}
        <span>{rank + 1}</span>
      </button>
    {/each}
  </div>
</div>

<style>
  .overview {
    position: fixed;
    inset: 0;
    z-index: 20;
    overflow-y: auto;
    padding: 20px;
    background: var(--desk);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 14px;
  }
  button {
    position: relative;
    padding: 0;
    border: 3px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    cursor: pointer;
    overflow: hidden;
  }
  button.current {
    border-color: var(--accent);
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
  }
  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
  span {
    position: absolute;
    left: 6px;
    bottom: 4px;
    padding: 0 6px;
    border-radius: 3px;
    background: var(--panel);
    font-size: 12px;
  }
</style>
