<!--
  What reduces a list of a library: the words to look for and, under them, the keywords in use. Several keywords chosen
  keep only what has them all. What goes beside the search (the order of the list) is given by the window.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { KeywordCount } from "../../wire/KeywordCount";
  import { say } from "../../words/words";
  import { toggled } from "../bibliography/keywords";

  interface Props {
    /** The words typed. */
    query: string;
    /** What the box looks for, in it while it is empty. */
    label: string;
    /** How to search, when the mouse rests on it. */
    help?: string;
    /** The keywords in use, the most used first; none to offer no such filter. */
    keywords?: KeywordCount[];
    /** The keywords chosen. */
    wanted?: string[];
    /** A key pressed in the box. */
    onkey?: (event: KeyboardEvent) => void;
    beside?: Snippet;
  }
  let { query = $bindable(), label, help, keywords = [], wanted = $bindable([]), onkey, beside }: Props = $props();

  /** How many keywords show at first: a library may have hundreds. */
  let most = $state(12);
  /** Those chosen stay in sight, however few entries have them. */
  const offered = $derived(keywords.filter((word, rank) => rank < most || wanted.includes(word.keyword)));
  let box: HTMLInputElement | undefined = $state();

  /** Puts the keyboard in the box, with its words selected: typing replaces them. */
  export function focus(): void {
    box?.select();
  }
</script>

<div class="line">
  <input type="search" bind:this={box} bind:value={query} data-tip={help} aria-label={label} placeholder={label} onkeydown={onkey} />
  {@render beside?.()}
</div>
{#if keywords.length > 0}
  <div class="line" role="group" aria-label={say("keywords.filter")}>
    {#each offered as { keyword, count } (keyword)}
      <button type="button" class="chip" aria-pressed={wanted.includes(keyword)} onclick={() => (wanted = toggled(wanted, keyword))}>{keyword} <span class="count">{count}</span></button>
    {/each}
    {#if keywords.length > offered.length}
      <button type="button" class="link" onclick={() => (most = keywords.length)}>{say("library.showMore", { count: keywords.length - offered.length })}</button>
    {/if}
  </div>
{/if}

<style>
  .line {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
  }
  input {
    flex: 1;
    min-width: 0;
  }
  .count {
    color: var(--ink-soft);
  }
  .chip[aria-pressed="true"] {
    background-color: var(--accent-soft);
  }
  .link {
    font-size: var(--text-small);
  }
</style>
