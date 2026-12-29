<!--
  Find and replace: a bar above the pages.

  What is searched is a document or a presentation (`find/finder.ts`). The words typed are
  looked for on the Rust side (`edit/find.rs` of each), which gives every place they are at. Enter goes to the next one, Shift+Enter to the one
  before; the place gone to is selected in the pages, which scroll to it.
-->
<script lang="ts" generics="Place">
  import type { Finder } from "../find/finder";
  import type { Query } from "../wire/Query";
  import { say } from "../words/words";
  import Icon from "../icons/Icon.svelte";

  interface Props {
    finder: Finder<Place>;
    /** Called when the bar is closed: the keyboard goes back to the pages. */
    onclose: () => void;
  }
  let { finder, onclose }: Props = $props();

  let words = $state("");
  let replacement = $state("");
  let matchCase = $state(false);
  let wholeWords = $state(false);
  /** The places where the words are, in the order of the document. */
  let found: Place[] = $state([]);
  /** The rank in `found` of the place last gone to; -1 before the first. */
  let at = $state(-1);
  let field: HTMLInputElement | undefined = $state();
  let replaceField: HTMLInputElement | undefined = $state();

  const query = $derived<Query>({ words, match_case: matchCase, whole_words: wholeWords });

  // The field takes the keyboard as soon as the bar shows.
  $effect(() => field?.focus());

  // Looked for again when the words change, and after every change of the document.
  $effect(() => {
    void finder.revision;
    const asked = query;
    const rank = (questions += 1);
    void finder.find(asked).then((places) => {
      // An answer to an earlier question is dropped.
      if (asked !== query) return;
      answers = rank;
      found = places;
      answered = asked;
      if (at >= places.length) at = places.length - 1;
      // Enter was pressed before this answer came: it is obeyed now.
      const step = waiting;
      waiting = null;
      if (step) go(step);
    });
  });
  /** How many times the finds were asked for, and which of these questions `found` answers. */
  let questions = 0;
  let answers = 0;
  /** Whether the title, the abstract or the keywords have the words too: they are written in a panel. */
  let inTitleBlock = $state(false);
  $effect(() => {
    void finder.revision;
    const asked = query;
    void finder.titleBlock?.has(asked).then((has) => {
      if (asked === query) inTitleBlock = has;
    });
  });

  // Other words: the count starts again before the first find, and other places are marked.
  $effect(() => {
    at = -1;
    finder.show(null);
    finder.mark?.(query);
    return () => finder.mark?.(null);
  });

  /** The query `found` answers; another one while the answer to the last is awaited. */
  let answered: Query | null = $state.raw(null);
  /** The step asked for while the finds of the words just typed were not known yet. */
  let waiting: 1 | -1 | null = null;

  /** Goes to the next find (`step` 1) or the one before (-1), around the ends. */
  function go(step: 1 | -1): void {
    if (answered !== query) {
      waiting = step;
      return;
    }
    if (found.length === 0) return;
    // Before the first, "next" is the first and "previous" the last.
    const from = at < 0 && step < 0 ? 0 : at;
    at = (from + step + found.length) % found.length;
    show();
  }

  /** Selects the current find in the pages. */
  function show(): void {
    const place = found[at];
    if (place) finder.show(place);
  }

  /** Replaces the current find and goes to the next. */
  function replaceOne(): void {
    const place = found[at];
    if (!place) return go(1);
    finder.replace(place, replacement);
    // The finds are counted again once the document has changed; the one that
    // followed is then at this rank. It is shown when the new list arrives.
    replacedAfter = questions;
  }
  /**
   * How many questions were asked when a find was replaced, until the list without it arrives: the
   * find at the current rank is then shown. An answer to one of them has the places as they were.
   */
  let replacedAfter: number | null = null;
  $effect(() => {
    void found;
    if (replacedAfter === null || answers <= replacedAfter) return;
    replacedAfter = null;
    if (found.length > 0) {
      at = Math.min(Math.max(at, 0), found.length - 1);
      show();
    }
  });

  function replaceAll(): void {
    if (found.length > 0) finder.replaceAll(query, replacement);
  }

  function keyDown(event: KeyboardEvent): void {
    if (event.key === "Enter" && event.target === field) {
      event.preventDefault();
      go(event.shiftKey ? -1 : 1);
    } else if (event.key === "Enter" && event.target === replaceField) {
      event.preventDefault();
      replaceOne();
    }
  }

  /**
   * Wherever the keyboard is, in the bar or back in the pages: Escape closes the bar, and the
   * shortcut that opened it comes back to it.
   */
  function anywhere(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      onclose();
    } else if (event.key.toLowerCase() === "f" && (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey) {
      field?.select();
    }
  }
</script>

<svelte:window onkeydown={anywhere} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form class="find" role="search" aria-label={say("find.title")} onkeydown={keyDown} onsubmit={(event) => event.preventDefault()}>
  <div class="part">
    <input bind:this={field} bind:value={words} aria-label={say("find.words")} placeholder={say("find.words")} spellcheck="false" />
    <span class="count" data-find="count">
      <!-- Nothing is said of words that are still looked for. -->
      {#if words !== "" && answered === query}
        {#if found.length === 0}{say("find.none")}
        {:else if at < 0}{say("find.some", { count: found.length })}
        {:else}{say("find.count", { at: at + 1, of: found.length })}{/if}
      {/if}
    </span>
    <!-- Enter and Shift+Enter do the same: Tab goes straight to what replaces the words. -->
    <button type="button" tabindex="-1" class="quiet icon" data-tip={say("find.previous")} aria-label={say("find.previous")} onclick={() => go(-1)}><Icon name="up" /></button>
    <button type="button" tabindex="-1" class="quiet icon" data-tip={say("find.next")} aria-label={say("find.next")} onclick={() => go(1)}><Icon name="down" /></button>
  </div>
  <div class="part">
    <input bind:this={replaceField} bind:value={replacement} aria-label={say("find.replacement")} placeholder={say("find.replacement")} spellcheck="false" />
    <button type="button" disabled={found.length === 0} onclick={replaceOne}>{say("find.replace")}</button>
    <button type="button" disabled={found.length === 0} onclick={replaceAll}>{say("find.replaceAll")}</button>
    <!-- After the two fields: Tab goes from the words to what replaces them. -->
    {#if inTitleBlock}
      <button type="button" data-find="title-block" data-tip={say("find.titleBlock.help")} onclick={() => finder.titleBlock?.show()}>{say("find.titleBlock")}</button>
      <button type="button" data-find="replace-title-block" onclick={() => finder.titleBlock?.replace(query, replacement)}>{say("find.replaceInTitleBlock")}</button>
    {/if}
  </div>
  <div class="part">
    <label><input type="checkbox" bind:checked={matchCase} />{say("find.matchCase")}</label>
    <label><input type="checkbox" bind:checked={wholeWords} />{say("find.wholeWords")}</label>
  </div>
  <button type="button" class="quiet icon close" data-tip={say("find.close")} aria-label={say("find.close")} onclick={onclose}><Icon name="close" /></button>
</form>

<style>
  .find {
    position: relative;
    display: flex;
    align-items: center;
    /* In a narrow window what replaces goes under what finds, each button whole. */
    flex-wrap: wrap;
    gap: 4px 18px;
    padding: 4px 44px 4px var(--space-5);
    background: var(--panel);
    border-bottom: 1px solid var(--line);
  }
  input:not([type]) {
    width: 180px;
  }
  .count {
    min-width: 64px;
    color: var(--ink-soft);
  }
  label {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-right: 6px;
    color: var(--ink-soft);
    white-space: nowrap;
  }
  .part {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 6px;
  }
  button {
    white-space: nowrap;
  }
  /* At its corner, whatever goes to a second line. */
  button.close {
    position: absolute;
    top: 4px;
    right: var(--space-5);
  }
</style>
