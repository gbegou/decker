<!--
  The speaker's notes of a slide, to read while presenting (decker Talk). They are
  shown, not edited: bold, italic and code as such, a formula as its source (see
  slides/notes.ts). The size of the letters can be made larger or smaller.
-->
<script lang="ts">
  import { noteParagraphs } from "../../slides/notes";
  import type { Text } from "../../wire/Text";
  import { say } from "../../words/words";

  interface Props {
    /** The notes of the slide shown; `null` for none. */
    notes: Text | null;
    /** The size of the letters, in pixels. */
    size: number;
  }
  let { notes, size }: Props = $props();

  const paragraphs = $derived(notes ? noteParagraphs(notes) : []);
</script>

<section class="notes" aria-label={say("notes.title")} data-speaker-notes style:font-size="{size}px">
  {#if paragraphs.length === 0}
    <p class="none">{say("talk.noNotes")}</p>
  {:else}
    {#each paragraphs as paragraph}
      <p class:blank={paragraph.length === 0}>
        {#each paragraph as piece}<span
            class:bold={piece.bold}
            class:italic={piece.italic}
            class:underline={piece.underline}
            class:strike={piece.strike}
            class:code={piece.code}>{piece.text}</span
          >{/each}
      </p>
    {/each}
  {/if}
</section>

<style>
  .notes {
    height: 100%;
    overflow-y: auto;
    padding: 8px 14px;
    line-height: 1.45;
    color: var(--ink);
  }
  /* A new line is close to the one before, a new paragraph (after an empty line) is apart from it. */
  p {
    margin: 0 0 0.2em;
  }
  .blank {
    height: 0.5em;
  }
  .none {
    color: var(--ink-soft);
  }
  .bold {
    font-weight: 700;
  }
  .italic {
    font-style: italic;
  }
  .underline {
    text-decoration: underline;
  }
  .strike {
    text-decoration: line-through;
  }
  .code {
    font-family: var(--mono);
  }
</style>
