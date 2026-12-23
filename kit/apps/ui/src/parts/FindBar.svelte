<!--
  Find and replace: a bar above the pages.

  The words typed are looked for on the Rust side (decker-doc, edit/find.rs), which
  gives every place they are at. Enter goes to the next one, Shift+Enter to the one
  before; the place gone to is selected in the pages, which scroll to it.
-->
<script lang="ts">
  import type { OpenDocument } from "../document/open.svelte";
  import { selectionOf } from "../document/review";
  import type { Query } from "../wire/Query";
  import type { Span } from "../wire/Span";
  import { titleBlockHas } from "../document/titleBlock";
  import { say } from "../words/words";
  import Icon from "../icons/Icon.svelte";

  interface Props {
    document: OpenDocument;
    /** Called when the bar is closed: the keyboard goes back to the pages. */
    onclose: () => void;
    /** Opens the panel where the title block is written: the finds do not reach it. */
    ontitleblock: () => void;
  }
  let { document, onclose, ontitleblock }: Props = $props();

  let words = $state("");
  let replacement = $state("");
  let matchCase = $state(false);
  let wholeWords = $state(false);
  /** The places where the words are, in the order of the document. */
  let found: Span[] = $state([]);
  /** The rank in `found` of the place last gone to; -1 before the first. */
  let at = $state(-1);
  let field: HTMLInputElement | undefined = $state();
  let replaceField: HTMLInputElement | undefined = $state();

  const query = $derived<Query>({ words, match_case: matchCase, whole_words: wholeWords });

  // The field takes the keyboard as soon as the bar shows.
  $effect(() => field?.focus());

  // Looked for again when the words change, and after every change of the document.
  $effect(() => {
    void document.revision;
    const asked = query;
    void document.find(asked).then((places) => {
      // An answer to an earlier question is dropped.
      if (asked !== query) return;
      found = places;
      answered = asked;
      if (at >= places.length) at = places.length - 1;
      // Enter was pressed before this answer came: it is obeyed now.
      const step = waiting;
      waiting = null;
      if (step) go(step);
    });
  });
  /** Whether the title, the abstract or the keywords have the words too: they are written in a panel. */
  let inTitleBlock = $state(false);
  $effect(() => {
    void document.revision;
    const asked = query;
    void document.whole().then((whole) => {
      if (asked === query) inTitleBlock = whole !== null && titleBlockHas(whole.meta, asked);
    });
  });

  // Other words: the count starts again before the first find.
  $effect(() => {
    void query;
    at = -1;
  });

  /** The query `found` answers; another one while the answer to the last is awaited. */
  let answered: Query | null = null;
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
    const span = found[at];
    if (span) document.input({ type: "Select", value: selectionOf({ type: "Span", value: span })! });
  }

  /** Replaces the current find and goes to the next. */
  function replaceOne(): void {
    const span = found[at];
    if (!span) return go(1);
    document.run({ type: "ReplaceFound", value: { span, with: replacement } });
    // The finds are counted again once the document has changed; the one that
    // followed is then at this rank. It is shown when the new list arrives.
    showNext = true;
  }
  /** Whether the find at the current rank is to be shown when the list arrives. */
  let showNext = false;
  $effect(() => {
    void found;
    if (!showNext) return;
    showNext = false;
    if (found.length > 0) {
      at = Math.min(Math.max(at, 0), found.length - 1);
      show();
    }
  });

  function replaceAll(): void {
    if (found.length > 0) document.run({ type: "ReplaceAll", value: { query, with: replacement } });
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

  /** Escape closes the bar wherever the keyboard is: in the bar, or back in the pages. */
  function escape(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      onclose();
    }
  }
</script>

<svelte:window onkeydown={escape} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form class="find" role="search" aria-label={say("find.title")} onkeydown={keyDown} onsubmit={(event) => event.preventDefault()}>
  <input bind:this={field} bind:value={words} aria-label={say("find.words")} placeholder={say("find.words")} spellcheck="false" />
  <span class="count" data-find="count">
    {#if words !== ""}
      {found.length === 0 ? say("find.none") : say("find.count", { at: at + 1, of: found.length })}
    {/if}
  </span>
  {#if inTitleBlock}
    <button type="button" data-find="title-block" title={say("find.titleBlock.help")} onclick={ontitleblock}>{say("find.titleBlock")}</button>
  {/if}
  <!-- Enter and Shift+Enter do the same: Tab goes straight to what replaces the words. -->
  <button type="button" tabindex="-1" class="quiet icon" title={say("find.previous")} aria-label={say("find.previous")} onclick={() => go(-1)}><Icon name="up" /></button>
  <button type="button" tabindex="-1" class="quiet icon" title={say("find.next")} aria-label={say("find.next")} onclick={() => go(1)}><Icon name="down" /></button>
  <span class="gap"></span>
  <input bind:this={replaceField} bind:value={replacement} aria-label={say("find.replacement")} placeholder={say("find.replacement")} spellcheck="false" />
  <button type="button" disabled={found.length === 0} onclick={replaceOne}>{say("find.replace")}</button>
  <button type="button" disabled={found.length === 0} onclick={replaceAll}>{say("find.replaceAll")}</button>
  <label><input type="checkbox" bind:checked={matchCase} />{say("find.matchCase")}</label>
  <label><input type="checkbox" bind:checked={wholeWords} />{say("find.wholeWords")}</label>
  <button type="button" class="quiet icon close" title={say("find.close")} aria-label={say("find.close")} onclick={onclose}><Icon name="close" /></button>
</form>

<style>
  .find {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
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
    margin-left: 4px;
    color: var(--ink-soft);
    white-space: nowrap;
  }
  .gap {
    width: 12px;
  }
  button.close {
    margin-left: auto;
  }
</style>
