<!--
  The list offered after `@`, beside the caret: figures and sections of the document,
  acronyms, entries to cite. Shared by the pages of a document and the slides.

  It is placed in the window rather than on the page, so that it is whole near the bottom
  and the right of the window too (place.ts). The keys come to it through `Naming`: the
  keyboard stays in the text.
-->
<script lang="ts">
  import type { Naming } from "../document/naming.svelte";
  import { besideLine, type Line } from "../document/place";
  import { firstWords } from "../library/summary";
  import type { Citable } from "../wire/Citable";
  import type { Words } from "../words/en";
  import { say } from "../words/words";

  interface Props {
    naming: Naming;
    /** The line of the caret, in pixels of the window. */
    line: Line;
    /** Where there are entries to cite. */
    citable?: Citable;
  }
  let { naming, line, citable = "Entries" }: Props = $props();

  /** What to do to have entries to cite, when the list has none; nothing when it has. */
  const missing = $derived(citable === "Nothing" ? say("completion.noEntries") : citable === "InLibrary" && naming.pending?.typed === "" ? say("completion.inLibrary") : null);

  /** What to say when nothing has the name typed: `fig:` is not looked for among the papers. */
  const unmatched = $derived(
    /^(sec|fig|tab|eq|lst|thm):/.test(naming.pending?.typed ?? "") ? "completion.unknownLabel" : citable === "Nothing" ? "completion.unmatched" : "completion.unknown",
  );

  let list: HTMLElement | undefined = $state();
  let height = $state(0);
  let windowWidth = $state(0);
  let windowHeight = $state(0);
  const WIDTH = 420;
  const HIGHEST = 260;

  const place = $derived(
    besideLine(line, { width: WIDTH, height: Math.min(height || HIGHEST, HIGHEST) }, { width: windowWidth, height: windowHeight }),
  );

  // The offer the arrows chose is scrolled to when the list is longer than its room.
  $effect(() => {
    list?.children[naming.chosen]?.scrollIntoView({ block: "nearest" });
  });
</script>

<svelte:window bind:innerWidth={windowWidth} bind:innerHeight={windowHeight} />

{#if naming.offers.length > 0}
  <!-- `onmousedown` is stopped so that a click on an offer is not a click on the page. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="offers menu-box"
    bind:offsetHeight={height}
    style:left="{place.left}px"
    style:top="{place.top}px"
    style:max-height="{Math.min(HIGHEST, place.most)}px"
    onmousedown={(event) => {
      event.preventDefault();
      event.stopPropagation();
    }}
  >
  <ul role="listbox" aria-label={say("completion.title")} tabindex="-1" bind:this={list}>
    {#each naming.offers as offer, rank}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li
        role="option"
        aria-selected={rank === naming.chosen}
        class:chosen={rank === naming.chosen}
        onmousemove={() => (naming.chosen = rank)}
        onclick={() => naming.accept(offer)}
      >
        <span class="name">{offer.candidate.label}</span>
        <span class="detail">{offer.candidate.detail}</span>
        {#if rank === naming.chosen && offer.summary !== ""}
          <span class="summary" data-summary>{firstWords(offer.summary)}</span>
        {/if}
        <span class="kind">{say(`completion.${offer.kind}` as keyof Words)}</span>
      </li>
    {/each}
  </ul>
  {#if missing}<p class="missing" role="status">{missing}</p>{/if}
  </div>
{:else if naming.nothing}
  <div class="offers menu-box says" role="status" bind:offsetHeight={height} style:left="{place.left}px" style:top="{place.top}px">
    <p>{naming.pending?.typed ? say(unmatched, { name: naming.pending.typed }) : say("completion.nothing")}</p>
    {#if missing}<p>{missing}</p>{/if}
  </div>
{/if}

<style>
  .offers {
    position: fixed;
    z-index: 40;
    width: 420px;
    overflow: auto;
    cursor: default;
    font-family: var(--font);
    font-size: var(--text);
    color: var(--ink);
    box-sizing: border-box;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  p {
    margin: 0;
    padding: 4px 8px;
    color: var(--ink-soft);
  }
  /* What is to do, under what there is: the list goes on above it. */
  .missing {
    margin-top: 4px;
    padding-top: 6px;
    border-top: 1px solid var(--line);
    font-size: var(--text-small);
  }
  li {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0 12px;
    padding: 4px 8px;
    border-radius: var(--radius);
  }
  li.chosen {
    background: var(--accent-soft);
  }
  .name {
    font-family: var(--mono);
  }
  .kind {
    grid-row: 1;
    grid-column: 2;
    font-size: var(--text-small);
    color: var(--ink-soft);
  }
  .detail {
    grid-column: 1 / -1;
    color: var(--ink-soft);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .summary {
    grid-column: 1 / -1;
    margin-top: 2px;
    font-size: var(--text-small);
  }
</style>
