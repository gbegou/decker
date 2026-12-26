<!--
  The offer to go on where the document was left, over the top of the pages while it opens.

  The document opens at its start, always the same: the line goes away as soon as the person does
  something with it, a key or a scroll. It lies over the pages and not above them, so that nothing
  moves under the mouse when it comes or goes.
-->
<script lang="ts">
  import type { OpenDocument } from "../document/open.svelte";
  import { say } from "../words/words";

  interface Props {
    document: OpenDocument;
    /** Goes to where it was left. */
    ongo: () => void;
  }
  let { document, ongo }: Props = $props();

  /** The section it was left in, while that is offered. */
  let section: string | null = $state(null);
  /** Whether the person went on already, one way or another. */
  let over = $state(false);
  let line: HTMLElement | undefined = $state();

  /** The keys that do nothing by themselves; F6 goes to the line, among other places. */
  const PASSING = ["Shift", "Control", "Alt", "AltGraph", "Meta", "F6"];

  // While the person is asked about unsaved work, there is one question already, and the text may
  // be another one after it.
  $effect(() => {
    if (document.recovery || over) return;
    void document.leftAt().then((left) => {
      if (!over) section = left?.section ?? null;
    });
  });

  function keyDown(event: KeyboardEvent): void {
    if (PASSING.includes(event.key)) return;
    // Enter and Tab in the line are for the line.
    if (event.key !== "Escape" && line?.contains(event.target as Node)) return;
    over = true;
  }

  function scrolled(event: Event): void {
    // The pages only: the outline and the panels have their own way of scrolling.
    if (event.target instanceof Element && event.target.closest("[data-pane=text]")) over = true;
  }
</script>

<svelte:window onkeydowncapture={keyDown} onscrollcapture={scrolled} />

<!-- On a single page, everything is in view already. -->
{#if section !== null && !over && document.pages.length > 1}
  <div class="continue" role="status" data-pane="continue" bind:this={line}>
    <button
      type="button"
      onclick={() => {
        over = true;
        ongo();
      }}>{say("continue.at", { section })}</button>
  </div>
{/if}

<style>
  .continue {
    position: absolute;
    top: 6px;
    left: 50%;
    z-index: 2;
    max-width: 80%;
    transform: translateX(-50%);
  }
  button {
    max-width: 100%;
    overflow: hidden;
    background: var(--panel);
    font-size: var(--text-small);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
