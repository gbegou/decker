<!--
  The list that says what kind of text the caret is in (a paragraph, a heading, a list
  item) and changes it. What a word processor calls the paragraph style.
-->
<script lang="ts">
  import type { OpenDocument } from "../document/open.svelte";
  import { choiceOf, LETTER_SHAPES, SHAPES } from "../document/shapes";
  import type { BlockKind } from "../wire/BlockKind";
  import type { Words } from "../words/en";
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

  /** Whether the document is laid out as a letter, asked when the list is about to be opened. */
  let isLetter = $state(false);
  function ask(): void {
    void document.whole().then((whole) => (isLetter = whole?.layout.page.letter ?? false));
  }
  const choices = $derived(isLetter || LETTER_SHAPES.some((choice) => choice.key === key) ? [...SHAPES, ...LETTER_SHAPES] : SHAPES);

  /** The words for a shape that is not in the list. */
  function other(): string {
    if (shape?.type === "Heading") return say("shape.heading", { level: shape.value });
    if (shape?.type === "Theorem" || shape?.type === "Styled") return shape.value;
    return "";
  }

  /** The kinds of blocks that have no style: the list says what they are instead of nothing. */
  const KINDS: Partial<Record<BlockKind["type"], keyof Words>> = {
    Code: "inspector.code",
    Equation: "inspector.equation",
    Figure: "inspector.figure",
    Raw: "inspector.raw",
    Table: "inspector.table",
  };
  /** The block the selection is in, where no style can be given. */
  const plain = $derived.by((): number | null => {
    const selection = document.shown?.selection;
    if (!selection || shape || selection.type === "Nothing") return null;
    return selection.type === "Block" ? selection.value : selection.value.focus.block;
  });
  /** What it is, in words; empty until the document has said it. */
  let kind = $state("");
  $effect(() => {
    const asked = plain;
    if (asked === null) {
      kind = "";
      return;
    }
    void document.block(asked).then((found) => {
      if (asked !== plain) return;
      const words = found ? KINDS[found.kind.type] : undefined;
      kind = words ? say(words) : "";
    });
  });

  let list: HTMLSelectElement | undefined = $state();
  /** Opens the list with the keyboard in it: what the command does. */
  export function open(): void {
    list?.focus();
    // A browser may refuse to open a list by itself: the arrows choose in it all the same.
    try {
      list?.showPicker();
    } catch {
      return;
    }
  }

  function chosen(event: Event): void {
    const picked = choices.find((choice) => choice.key === (event.currentTarget as HTMLSelectElement).value);
    if (picked) document.input({ type: "Shape", value: picked.shape });
    onwent?.();
  }
</script>

<select bind:this={list} value={key} disabled={!shape} aria-label={say("shape.title")} data-tip={say("shape.title")} onchange={chosen} onfocus={ask} onpointerenter={ask}>
  {#if !shape}<option value="">{kind}</option>{/if}
  {#if key === "other"}<option value="other">{other()}</option>{/if}
  {#each choices as choice (choice.key)}
    <option value={choice.key}>{say(choice.words)}</option>
  {/each}
</select>

<style>
  select {
    min-height: var(--control);
    min-width: 136px;
    margin: 0 6px 0 4px;
    background-color: var(--button);
  }
</style>
