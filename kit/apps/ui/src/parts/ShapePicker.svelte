<!--
  The list that says what kind of text the caret is in (a paragraph, a heading, a list
  item) and changes it. What a word processor calls the paragraph style.
-->
<script lang="ts">
  import type { OpenDocument } from "../document/open.svelte";
  import { choiceOf, SHAPES } from "../document/shapes";
  import { say } from "../words/words";

  interface Props {
    document: OpenDocument;
    /** Called after a choice, so that the app gives the keyboard back to the pages. */
    onwent?: () => void;
  }
  let { document, onwent }: Props = $props();

  /** The shape at the caret; `null` where there is none to change (a table, no caret). */
  const shape = $derived(document.shown?.shape ?? null);
  /** Its entry in the list; "other" for a shape the list does not offer. */
  const key = $derived(shape ? (choiceOf(shape)?.key ?? "other") : "");

  /** The words for a shape that is not in the list. */
  function other(): string {
    if (shape?.type === "Heading") return say("shape.heading", { level: shape.value });
    if (shape?.type === "Theorem" || shape?.type === "Styled") return shape.value;
    return "";
  }

  function chosen(event: Event): void {
    const picked = SHAPES.find((choice) => choice.key === (event.currentTarget as HTMLSelectElement).value);
    if (picked) document.input({ type: "Shape", value: picked.shape });
    onwent?.();
  }
</script>

<select value={key} disabled={!shape} aria-label={say("shape.title")} title={say("shape.title")} onchange={chosen}>
  {#if !shape}<option value=""></option>{/if}
  {#if key === "other"}<option value="other">{other()}</option>{/if}
  {#each SHAPES as choice (choice.key)}
    <option value={choice.key}>{say(choice.words)}</option>
  {/each}
</select>

<style>
  select {
    height: 28px;
    min-width: 130px;
    margin: 0 4px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
    color: var(--ink);
    font: inherit;
  }
  select:disabled {
    opacity: 0.5;
  }
</style>
