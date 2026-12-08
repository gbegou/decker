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

<nav class="outline" aria-label={say("outline.title")}>
  <h2>{say("outline.title")}</h2>
  {#each entries as entry (entry.block)}
    <button type="button" style:padding-left="{(entry.level - 1) * 12 + 10}px" onclick={() => go(entry)}>
      {entry.title}
    </button>
  {:else}
    <p>{say("outline.empty")}</p>
  {/each}
</nav>

<style>
  .outline {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: auto;
    background: var(--panel);
  }
  h2 {
    margin: 0;
    padding: 10px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-soft);
  }
  button {
    border: 0;
    background: none;
    text-align: left;
    padding: 4px 10px;
    cursor: pointer;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    flex: none;
  }
  button:hover {
    background: var(--hover);
  }
  p {
    margin: 0;
    padding: 4px 10px;
    color: var(--ink-soft);
  }
</style>
