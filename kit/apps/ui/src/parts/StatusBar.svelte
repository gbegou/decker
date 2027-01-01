<!-- The line at the bottom of the window: how long the document (or the presentation)
     is, whether it is saved, the zoom. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { diagnosis } from "../diagnosis/diagnosis.svelte";
  import type { Macros } from "../macros/macros.svelte";
  import { pythonInUse } from "../macros/pythons.svelte";
  import { say, told } from "../words/words";
  import DebugMark from "./diagnosis/DebugMark.svelte";

  /** What is open, as far as this bar is concerned: an open document or presentation. */
  interface Open {
    modified: boolean;
    refused: string | null;
    /** What is wrong in it. */
    diagnostics: readonly unknown[];
  }

  interface Props {
    document: Open;
    /**
     * What is counted, first in the bar, each under a name (its `data-status`, which
     * tests read): the pages and words of a document, the slides of a presentation.
     */
    counts: { name: string; text: string }[];
    zoom: number;
    /** Opens the problems, whose number is said while there are some; `null` while they show. */
    onproblems?: (() => void) | null;
    /** The button of the tracked changes: that they are recorded, how many wait. */
    review?: { text: string; help: string; open: () => void } | null;
    /** What a click does on the sign that the numbers are out of date; `null` while they are right. */
    numbers?: (() => void) | null;
    /**
     * The button that opens the panel of properties for what the caret is in (a heading,
     * a table): its words and what a click does. `null` when there is none to offer.
     */
    properties?: { text: string; help: string; open: () => void } | null;
    /** The macros of the window: the bar names the Python they run on once that is known, and a click opens the list. */
    macros?: Macros | null;
    /**
     * Spelling and language, for a text document; a presentation has none. The language
     * at the caret (its name), what a click on it does, whether spelling is on and what
     * a click on that does, and the languages said to have no dictionary.
     */
    language?: {
      name: string;
      choose: (button: HTMLElement) => void;
      spelling: boolean;
      toggle: () => void;
      missing: { tag: string; name: string }[];
      folder: string;
      dismiss: (tag: string) => void;
      /** A passing notice about spelling (F7 went round the document); `null` for none. */
      notice?: string | null;
    };
  }
  let { document, counts, zoom, language, numbers = null, properties = null, review = null, onproblems = null, macros = null }: Props = $props();

  /** The Python in use, or how much of decker's own came while it is on its way. */
  const python = $derived.by(() => {
    const progress = macros?.pythons.progress ?? null;
    if (progress !== null) return say("python.getting", { percent: Math.floor(progress * 100) });
    return pythonInUse(macros?.pythons.used ?? null);
  });

  /** The debug mode of this window, whose mark is in this bar while it shows. */
  const wrong = diagnosis();
  $effect(() => {
    if (!wrong) return;
    // Read without following it: the count is changed here.
    untrack(() => (wrong.bars += 1));
    return () => (wrong.bars -= 1);
  });
</script>

{#if document.refused}
  <!-- Whole, over the window: what to do is said last, and one line of the bar would cut it. -->
  <div class="toast" role="alert" data-refused>
    {told(document.refused)}
    <button type="button" onclick={() => (document.refused = null)}>{say("news.close")}</button>
  </div>
{/if}
<div class="status">
  {#each counts as count}
    <span data-status={count.name}>{count.text}</span>
  {/each}
  <span data-status="saved" class:modified={document.modified}>
    {document.modified ? say("status.modified") : say("status.saved")}
  </span>
  {#if onproblems && document.diagnostics.length > 0}
    <button type="button" class="plain chip" data-status="problems" data-tip={say("status.problems.help")} onclick={onproblems}>
      {say("status.problems", { count: document.diagnostics.length })}
    </button>
  {/if}
  {#if review}
    <button type="button" class="plain chip" data-status="review" data-tip={review.help} onclick={review.open}>{review.text}</button>
  {/if}
  {#if numbers}
    <button type="button" class="plain" data-status="old-numbers" data-tip={say("status.oldNumbers.help")} onclick={numbers}>
      {say("status.oldNumbers")}
    </button>
  {/if}
  {#if language?.notice}
    <span class="notice" role="status" data-status="spelling-notice">{language.notice}</span>
  {/if}
  {#if language}
    {#each language.missing as missing (missing.tag)}
      <span class="notice" data-status="no-dictionary" data-tip={language.folder ? say("spell.putDictionary", { folder: language.folder }) : undefined}>
        {say("spell.noDictionary", { language: missing.name, tag: missing.tag })}
        {#if language.folder}{say("spell.putDictionary", { folder: language.folder })}{/if}
        <button type="button" class="plain" onclick={() => language.dismiss(missing.tag)}>{say("spell.hide")}</button>
      </span>
    {/each}
  {/if}
  {#if wrong}<DebugMark diagnosis={wrong} />{/if}
  <span class="spring"></span>
  {#if properties}
    <button type="button" class="plain chip" data-status="properties" data-tip={properties.help} onclick={properties.open}>
      {properties.text}
    </button>
  {/if}
  {#if macros && python}
    <button type="button" class="plain" data-status="python" data-tip={say("macroInterpreter.help")} onclick={() => macros.pythons.show()}>{python}</button>
  {/if}
  {#if language}
    <button
      type="button"
      class="plain"
      data-status="language"
      data-tip={say("status.language", { name: language.name })}
      onclick={(event) => language.choose(event.currentTarget)}
    >
      {language.name}
    </button>
    <button
      type="button"
      class="plain"
      data-status="spelling"
      aria-pressed={language.spelling}
      data-tip={say("status.spelling.help")}
      onclick={language.toggle}
    >
      {language.spelling ? say("status.spellingOn") : say("status.spellingOff")}
    </button>
  {/if}
  <span>{say("status.zoom", { percent: Math.round(zoom * 100) })}</span>
</div>

<style>
  .status {
    display: flex;
    align-items: center;
    gap: 16px;
    min-height: 18px;
    padding: 3px 12px;
    background: var(--panel);
    border-top: 1px solid var(--line);
    color: var(--ink-soft);
    font-size: var(--text-small);
    white-space: nowrap;
  }
  /* In a small window, or with large text, on two lines rather than past the edge. */
  @media (max-width: 860px) {
    .status {
      flex-wrap: wrap;
      gap: 0 16px;
    }
  }
  .modified {
    color: var(--warning);
  }
  .notice {
    color: var(--ink-soft);
  }
  /* A part of the bar that can be clicked looks like the text around it, until the pointer is on it. */
  .plain {
    min-height: 18px;
    margin: 0 -6px;
    padding: 0 6px;
    border: 0;
    background-color: transparent;
    color: inherit;
  }
  /* The button of the properties: a small outlined label, so that it reads as something to
     press without drawing the eye from the page. */
  .chip {
    border: 1px solid var(--line-button);
    border-radius: 9px;
    margin: 0;
  }
  .spring {
    flex: 1;
  }
  .notice {
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
