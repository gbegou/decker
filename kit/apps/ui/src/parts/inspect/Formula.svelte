<!--
  The field where a formula is written, in Typst's math syntax. Used for a formula in
  a line of text and for an equation on its own.

  What is typed is sent after a short pause, so the page shows the formula as it is
  being written: the page is the preview.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import { say } from "../../words/words";

  interface Props {
    /** The formula as the document has it. */
    source: string;
    /** Called with the formula as typed, after a pause. */
    onchange: (source: string) => void;
    /** Called when the person is done (Enter or Escape). */
    ondone: () => void;
  }
  let { source, onchange, ondone }: Props = $props();

  /** How long after the last key the formula is sent, in milliseconds. */
  const PAUSE = 200;

  let field: HTMLTextAreaElement | undefined = $state();
  /** What is in the field. It follows the document unless the person is typing. */
  // The first value is the formula of the document; the effect below keeps it so.
  // svelte-ignore state_referenced_locally
  let typed = $state(source);
  let waiting: ReturnType<typeof setTimeout> | undefined;

  // The formula changed in the document (an undo, another formula selected): the
  // field shows it, unless this very text is on its way there.
  $effect(() => {
    if (waiting === undefined) typed = source;
  });

  /** Sends what was typed now, if it was not sent yet. */
  function send(): void {
    if (waiting === undefined) return;
    clearTimeout(waiting);
    waiting = undefined;
    // An empty formula cannot be written in the document: it is kept until there
    // is something in it.
    if (typed.trim() !== "") onchange(typed);
  }

  function changed(): void {
    clearTimeout(waiting);
    waiting = setTimeout(send, PAUSE);
  }

  function keyDown(event: KeyboardEvent): void {
    // Enter ends the formula; with Shift it is a new line in the field.
    if ((event.key === "Enter" && !event.shiftKey) || event.key === "Escape") {
      event.preventDefault();
      send();
      ondone();
    }
  }

  /** Gives the keyboard to the field, with its content selected: typing replaces it. */
  export function focus(): void {
    field?.focus();
    field?.select();
  }

  onDestroy(send);
</script>

<label>
  <span>{say("formula.title")}</span>
  <textarea
    bind:this={field}
    bind:value={typed}
    rows="3"
    spellcheck="false"
    autocapitalize="off"
    oninput={changed}
    onkeydown={keyDown}
    onblur={send}
  ></textarea>
  <small>{say("formula.hint")}</small>
</label>

<style>
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  span {
    font-weight: 600;
  }
  textarea {
    resize: vertical;
    padding: 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: #1d2230;
    font-family: ui-monospace, "SF Mono", Menlo, Consolas, monospace;
    font-size: 13px;
  }
  textarea:focus {
    outline: 2px solid var(--accent);
    outline-offset: -1px;
  }
  small {
    color: var(--ink-soft);
  }
</style>
