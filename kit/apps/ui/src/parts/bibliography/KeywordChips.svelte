<!--
  The keywords of one entry, as chips with a box to add more.

  The box suggests the keywords already used (those of the document and of the library, as
  `known`), matching without regard to case or accents, so that one picks an existing
  keyword rather than typing a variant. Typing a word that is already used in another
  spelling adds the spelling in use. The parent owns the list: this reports each change.
-->
<script lang="ts">
  import type { KeywordCount } from "../../wire/KeywordCount";
  import { say } from "../../words/words";
  import { spellingFor, suggest, withKeyword } from "./keywords";
  import Icon from "../../icons/Icon.svelte";

  interface Props {
    items: string[];
    /** Every keyword in use, the most used first. */
    known: KeywordCount[];
    onchange: (items: string[]) => void;
  }
  let { items, known, onchange }: Props = $props();

  let typed = $state("");
  /** The suggestion the arrows are on, or -1. */
  let at = $state(-1);

  const offered = $derived(suggest(typed, known, items));

  let field = $state<HTMLInputElement>();

  // The chips above the box push it down: it stays in sight for the next word.
  $effect(() => {
    void items;
    if (field && document.activeElement === field) field.scrollIntoView({ block: "nearest" });
  });

  /** Adds a word (the spelling in use if there is one) and clears the box. */
  function add(word: string): void {
    const next = withKeyword(items, spellingFor(word, known));
    typed = "";
    at = -1;
    if (next !== items) onchange(next);
  }

  function key(event: KeyboardEvent): void {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      at = Math.min(offered.length - 1, Math.max(-1, at + step));
    } else if (event.key === "Enter" || event.key === "," || event.key === ";") {
      event.preventDefault();
      const word = offered[at] ?? typed;
      if (word.trim() !== "") add(word);
    } else if (event.key === "Backspace" && typed === "" && items.length > 0) {
      onchange(items.slice(0, -1));
    }
  }
</script>

<div class="chips" role="group" aria-label={say("keywords.field")}>
  <ul>
    {#each items as item (item)}
      <li class="chip">
        {item}
        <!-- Not among the fields Tab goes through: Backspace in the box takes the last word away. -->
        <button type="button" tabindex="-1" aria-label={say("keywords.remove", { keyword: item })} onclick={() => onchange(items.filter((one) => one !== item))}><Icon name="close" size={12} /></button>
      </li>
    {/each}
  </ul>
  <input bind:this={field} bind:value={typed} onkeydown={key} oninput={() => (at = -1)} aria-label={say("keywords.add")} placeholder={say("keywords.add")} autocomplete="off" />
  {#if offered.length > 0}
    <ul class="offered" role="listbox" aria-label={say("keywords.suggestions")}>
      {#each offered as word, number (word)}
        <li role="option" aria-selected={number === at}>
          <button type="button" class="chip" class:on={number === at} onclick={() => add(word)}>{word}</button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .chips {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  ul {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .chip button {
    min-height: 0;
    padding: 2px;
    margin-right: -5px;
    border: 0;
    background: none;
    color: var(--ink-soft);
  }
  .offered button {
    border-style: dashed;
    color: var(--accent);
  }
  .offered button.on {
    background-color: var(--accent-soft);
  }
</style>
