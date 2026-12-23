<!--
  The sections of the document, as a list. A click goes to the section.

  The list is asked again from the session whenever the document changes (its
  `revision` grows).
-->
<script lang="ts">
  import type { OpenDocument } from "../document/open.svelte";
  import type { OutlineEntry } from "../wire/OutlineEntry";
  import { say } from "../words/words";

  interface Props {
    document: OpenDocument;
    /** Called after a click, so that the app gives the keyboard back to the pages. */
    onwent?: () => void;
  }
  let { document, onwent }: Props = $props();

  let entries: OutlineEntry[] = $state([]);

  $effect(() => {
    // Reading `revision` here is what makes this run again after every change.
    void document.revision;
    void document.outline().then((found) => (entries = found));
  });

  /** Puts the caret at the start of a heading; the pages scroll to it. */
  function go(entry: OutlineEntry): void {
    const at = { block: entry.block, part: { type: "Body" as const }, offset: 0 };
    document.input({ type: "Select", value: { type: "Text", value: { anchor: at, focus: at } } });
    onwent?.();
  }
</script>

<nav class="pane outline" aria-label={say("outline.title")}>
  <h2 class="pane-title">{say("outline.title")}</h2>
  {#each entries as entry (entry.block)}
    <button type="button" class="row-button" style:padding-left="{(entry.level - 1) * 14 + 12}px" onclick={() => go(entry)}>
      {entry.title}
    </button>
  {:else}
    <p>{say("outline.empty")}</p>
  {/each}
</nav>

<style>
  .outline {
    overflow: auto;
  }
  button {
    display: block;
    flex: none;
    min-height: 26px;
    padding: 3px 12px;
    border-radius: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  p {
    padding: 4px 12px;
    color: var(--ink-soft);
  }
</style>
