<!--
  The frame of a manager (bibliography, notations): a title with the button that moves it
  between the side of the pages and a window of its own, the switch between the document's
  list and the library on top, the list, and a place for the form beside it.

  It is one component for both places. In a window there is room, so the list stands on the
  left and the form on the right; at the width of a side panel they stack, the form above
  the list. The width of the frame decides (a container query), not the window it is in, so
  nothing is written twice.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { say } from "../../words/words";

  interface Props {
    /** The name of the manager. */
    title: string;
    /** How much it holds, as words ("12 entries"). */
    count: string;
    /** Whether it is in a window of its own (then the button docks it) or beside the pages. */
    windowed?: boolean;
    /** What the button does: dock the window, or open the docked panel in a window. */
    onplace?: () => void;
    /** Whether a form is open: the right side shows it, or a hint when nothing is. */
    busy: boolean;
    /** The top: which source is listed, and the views. */
    head: Snippet;
    /** The left: the buttons, the messages, the search and the list. */
    list: Snippet;
    /** The right: the form of the entry being edited, an import being reviewed. */
    detail: Snippet;
  }
  let { title, count, windowed = false, onplace, busy, head, list, detail }: Props = $props();
</script>

<section class="manager" class:windowed aria-label={title}>
  <header>
    <h2>{title} <span class="count">{count}</span></h2>
    {#if onplace}
      <button type="button" class="place" onclick={onplace}>{windowed ? say("panel.dock") : say("panel.detach")}</button>
    {/if}
  </header>
  {@render head()}
  <div class="body">
    <!-- The form comes first: at a narrow width it stands above the list, where the eye is. -->
    <div class="detail" class:busy>
      {#if busy}
        {@render detail()}
      {:else}
        <p class="hint">{say("panel.hint")}</p>
      {/if}
    </div>
    <div class="list">{@render list()}</div>
  </div>
</section>

<style>
  .manager {
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    gap: 8px;
    height: 100%;
    box-sizing: border-box;
    padding: 10px;
    background: var(--panel);
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  h2 {
    flex: 1;
    margin: 0;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-soft);
  }
  .count {
    font-weight: 400;
    text-transform: none;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    overflow: auto;
  }
  .list,
  .detail {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  /* Beside the pages the form is only there while it is used. */
  .detail:not(.busy) {
    display: none;
  }
  .hint {
    margin: 0;
    color: var(--ink-soft);
    font-size: 11px;
  }

  /* With room, the list and the form stand side by side, each scrolling on its own. */
  @container (min-width: 640px) {
    .body {
      display: grid;
      grid-template-columns: minmax(280px, 1fr) minmax(320px, 1.2fr);
      gap: 16px;
      overflow: hidden;
    }
    .list,
    .detail {
      grid-row: 1;
      min-height: 0;
      overflow: auto;
    }
    .list {
      grid-column: 1;
    }
    .detail,
    .detail:not(.busy) {
      display: flex;
      grid-column: 2;
      padding-left: 16px;
      border-left: 1px solid var(--line);
    }
  }
</style>
