<!--
  What changed in a document since one of its versions, in the place of its pages: the pages with the changes marked,
  and a list of them beside. Nothing here can change the document: it is another session, with pages of its own
  (`OpenDocument.compareWith`), closed with this view.
-->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { signedOn } from "../document/dates";
  import type { ShownComparison } from "../document/comparison";
  import { layoutInWords } from "../document/proposedFields";
  import { selectionOf } from "../document/review";
  import type { TrackedChange } from "../wire/TrackedChange";
  import { say, told } from "../words/words";
  import Pages from "./Pages.svelte";
  import ProposedFields from "./ProposedFields.svelte";

  interface Props {
    /** What was found. */
    comparison: ShownComparison;
    /** Writes the pages as they show here in a PDF. */
    onexport: () => void;
    onclose: () => void;
  }
  let { comparison, onexport, onclose }: Props = $props();

  let pages: Pages | undefined = $state();
  let bar: HTMLElement | undefined = $state();
  /** The zoom at which a page shows whole. */
  let fits = $state(1);
  /** The changes marked on the pages, in their order. */
  let changes = $state.raw<TrackedChange[]>([]);
  /** The one that was gone to last. */
  let at = $state(-1);

  /** Whether nothing is marked on the pages, and nothing beside them tells a change of the text. */
  const quiet = $derived(changes.length + comparison.title.length + comparison.layout.length + comparison.moved.length + comparison.files.length === 0);

  onMount(async () => {
    changes = (await comparison.pages.review())?.changes ?? [];
    await tick();
    bar?.querySelector<HTMLElement>("button")?.focus();
  });

  /** Shows a change on its page. */
  function go(rank: number): void {
    const change = changes[rank];
    const selection = change && selectionOf(change.scope);
    if (!selection) return;
    at = rank;
    const shown = comparison.pages.nextShown();
    comparison.pages.input({ type: "Select", value: selection });
    void shown.then(tick).then(() => pages?.show());
  }

  /** Goes to the change after the last one shown, or before it, round the ends. */
  function step(by: 1 | -1): void {
    if (changes.length > 0) go(at < 0 ? (by === 1 ? 0 : changes.length - 1) : (at + by + changes.length) % changes.length);
  }

  /** The words of a change; what it is about when it has none that can be seen. */
  function wordsOf(change: TrackedChange): string {
    if (change.words.trim() !== "") return change.words;
    return say(change.words === "" ? "review.noWords" : "review.space");
  }
</script>

<svelte:window
  onkeydown={(event) => {
    if (event.key === "Escape" && !event.defaultPrevented) {
      event.preventDefault();
      onclose();
    }
  }}
/>

<section class="comparison" aria-label={say("comparison.title")}>
  <div class="bar" bind:this={bar}>
    <strong>{say("comparison.since", { version: comparison.since })}</strong>
    <span class="gap"></span>
    <button type="button" disabled={changes.length === 0} onclick={() => step(-1)}>{say("comparison.previous")}</button>
    <button type="button" disabled={changes.length === 0} onclick={() => step(1)}>{say("comparison.next")}</button>
    <button type="button" data-tip={say("comparison.export.help")} onclick={onexport}>{say("comparison.export")}</button>
    <button type="button" class="main" onclick={onclose}>{say("comparison.close")}</button>
  </div>
  {#if comparison.pages.refused}<p class="refused" role="alert">{told(comparison.pages.refused)}</p>{/if}
  <div class="middle">
    <main><Pages bind:this={pages} document={comparison.pages} zoom={fits} bind:fits readonly /></main>
    <aside class="pane" aria-label={say("comparison.changes")}>
      <p class="by" data-comparison-count>{say("comparison.count", { count: changes.length })}</p>
      {#if comparison.moved.length > 0}
        <ul>{#each comparison.moved as moved}<li>{moved}</li>{/each}</ul>
      {/if}
      {#each comparison.title as line (line.name)}
        <article class="card" aria-label={say("review.differs.title", { name: line.name })}>
          <strong>{say("review.differs.title", { name: line.name })}</strong>
          <p class="deleted">{line.before ?? ""}</p>
          <p class="inserted">{line.after ?? ""}</p>
          <p class="by">{line.author || say("review.noAuthor")}</p>
        </article>
      {/each}
      {#if comparison.layout.length > 0}
        <article class="card" aria-label={say("comparison.layout")}>
          <strong>{say("comparison.layout")}</strong>
          <ProposedFields changes={layoutInWords(comparison.layout)} />
        </article>
      {/if}
      {#if comparison.files.length > 0}
        <article class="card" aria-label={say("comparison.files")}>
          <strong>{say("comparison.files")}</strong>
          <ul>{#each comparison.files as file}<li>{file}</li>{/each}</ul>
        </article>
      {/if}
      {#each changes as change, rank}
        <button type="button" class="card change" class:here={rank === at} aria-current={rank === at} onclick={() => go(rank)}>
          <strong>{say(change.revision.change === "Inserted" ? "review.inserted" : "review.deleted")}</strong>
          <span class={change.revision.change.toLowerCase()}>{wordsOf(change)}</span>
          <span class="by">{signedOn({ ...change.revision, author: change.revision.author || say("review.noAuthor") })}</span>
        </button>
      {/each}
      {#if quiet}<p class="by">{say("comparison.quiet")}</p>{/if}
    </aside>
  </div>
</section>

<style>
  .comparison {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    background: var(--panel);
    border-bottom: 1px solid var(--line);
  }
  .gap {
    flex: 1;
  }
  .middle {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  main {
    flex: 1;
    min-width: 0;
  }
  aside {
    width: 296px;
    flex: none;
    gap: 8px;
    padding: 12px;
    overflow: auto;
    border-left: 1px solid var(--line);
  }
  .card {
    border-left: 3px solid var(--warning);
    overflow-wrap: anywhere;
  }
  .change {
    display: flex;
    flex: none;
    flex-direction: column;
    align-items: start;
    height: auto;
    text-align: left;
  }
  .here {
    border-left-color: var(--accent);
    background: var(--accent-soft);
  }
  ul {
    margin: 0;
    padding-left: 18px;
  }
  .by {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .inserted {
    text-decoration: underline;
  }
  .deleted {
    text-decoration: line-through;
  }
  .refused {
    margin: 0;
    padding: 6px 8px;
    color: var(--error);
  }
</style>
