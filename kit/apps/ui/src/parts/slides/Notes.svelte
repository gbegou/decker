<!--
  The speaker's notes of the slide shown, in a plain field under the canvas. What is
  typed is sent after a short pause, and when the keyboard leaves (`SetNotes`). Notes
  that hold more than plain words (a formula, a style) are shown, not edited: they are
  edited in the source.
-->
<script lang="ts">
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { findSlide } from "../../slides/model";
  import { notesPlain, notesText } from "../../slides/text";
  import { say } from "../../words/words";

  interface Props {
    presentation: OpenPresentation;
  }
  let { presentation }: Props = $props();

  /** How long after the last key the notes are sent, in milliseconds. */
  const PAUSE = 500;

  const slide = $derived(findSlide(presentation.model, presentation.slide));
  const plain = $derived(slide ? notesPlain(slide.notes) : "");

  let field: HTMLTextAreaElement | undefined = $state();
  let waiting: ReturnType<typeof setTimeout> | undefined;
  /** The slide the notes typed belong to: they are sent to it even if another is shown meanwhile. */
  let typedFor: number | null = null;

  /** Sends the notes typed, if some were typed since they were last sent. */
  function send(): void {
    if (waiting === undefined || !field || typedFor === null) return;
    clearTimeout(waiting);
    waiting = undefined;
    const container = { type: "Slide" as const, value: typedFor };
    // The notes go to the slide they were typed for: it is shown (nothing chosen on it) first.
    if (presentation.slide !== typedFor) presentation.select({ type: "Elements", value: { container, elements: [] } });
    presentation.run({ type: "SetNotes", value: notesText(field.value) });
  }

  // The field shows the notes of the slide, unless the person is typing in it.
  $effect(() => {
    const text = plain;
    if (field && document.activeElement !== field && text !== null) field.value = text;
  });
</script>

<section class="notes" aria-label={say("notes.title")}>
  {#if slide && plain === null}
    <p>{say("notes.inSource")}</p>
  {:else}
    <textarea
      bind:this={field}
      data-notes
      placeholder={say("notes.hint")}
      disabled={!slide}
      oninput={() => {
        typedFor = presentation.slide;
        clearTimeout(waiting);
        waiting = setTimeout(send, PAUSE);
      }}
      onblur={send}
    ></textarea>
  {/if}
</section>

<style>
  .notes {
    height: 100%;
    display: flex;
    background: var(--panel);
  }
  textarea {
    flex: 1;
    margin: 0;
    padding: 8px 12px;
    border: 0;
    resize: none;
    background: var(--paper);
    color: var(--paper-ink);
    font: inherit;
    outline: none;
  }
  p {
    margin: 0;
    padding: 8px 12px;
    color: var(--ink-soft);
  }
</style>
