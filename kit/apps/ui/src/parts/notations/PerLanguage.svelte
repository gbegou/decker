<!--
  A text written once per language of the file: one box for each language, the default
  language first. With a single language the box is the plain one, without a language
  tag, so that a file in one language looks like any form.

  A language left empty has no text of its own: readers then fall back on the default
  language's. The first language is the default; its box stays even when empty.
-->
<script lang="ts">
  import type { Words } from "../../wire/Words";
  import { say } from "../../words/words";
  import { textIn, withText } from "./notations";

  interface Props {
    /** What the box is for: "What it stands for". */
    label: string;
    /** The texts written, one per language at most. */
    words: Words[];
    /** The languages of the file, the default first. */
    languages: string[];
    onchange: (words: Words[]) => void;
  }
  let { label, words, languages, onchange }: Props = $props();
</script>

{#each languages as language, rank (language)}
  <label>
    <span>
      {languages.length > 1 ? say("notations.inLanguage", { label, language }) : label}
      {#if rank > 0}<em class="fallback">{say("notations.fallsBack", { language: languages[0] ?? "" })}</em>{/if}
    </span>
    <input value={textIn(words, language)} oninput={(event) => onchange(withText(words, language, event.currentTarget.value, languages))} />
  </label>
{/each}

<style>
  label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 11px;
    color: var(--ink-soft);
  }
  .fallback {
    font-style: normal;
    opacity: 0.8;
  }
  input {
    padding: 4px 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--paper-ink);
    font: inherit;
  }
</style>
