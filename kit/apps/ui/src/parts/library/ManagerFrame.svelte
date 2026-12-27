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
  import Icon from "../../icons/Icon.svelte";

  interface Props {
    /** The name of the manager. */
    title: string;
    /** How much it holds, as words ("12 entries"). */
    count: string;
    /** What the right side says while no form is open. */
    hint: string;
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
  let { title, count, hint, windowed = false, onplace, busy, head, list, detail }: Props = $props();
</script>

<section class="manager" class:windowed aria-label={title}>
  <header>
    <h2>{title}</h2>
    <span class="count" data-tip={count || undefined}>{count}</span>
    {#if onplace}
      <button type="button" class="quiet icon" aria-label={windowed ? say("panel.dock") : say("panel.detach")} data-tip={windowed ? say("panel.dock") : say("panel.detach")} onclick={onplace}><Icon name={windowed ? "dock" : "detach"} /></button>
    {/if}
  </header>
  {@render head()}
  <div class="body">
    <!-- The form comes first: at a narrow width it stands above the list, where the eye is. -->
    <div class="detail" class:busy>
      {#if busy}
        {@render detail()}
      {:else}
        <p class="hint">{hint}</p>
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
    gap: 10px;
    height: 100%;
    box-sizing: border-box;
    padding: 7px 12px 12px;
    background: var(--panel);
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 24px;
  }
  /* Beside the pages, the button that closes the panel is on the right (SidePanel.svelte). */
  :global(.side-panel) header {
    padding-right: 30px;
  }
  h2 {
    flex: none;
  }
  .count {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
    overflow: auto;
    margin-right: -12px;
    padding-right: 12px;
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
    margin-top: 4px;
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
