<!--
  The speaker's notes of the slide shown, whatever the deck: the notes of a decker slide
  (`SpeakerNotes`, with their styles), the note of a page of a PDF from the file beside it
  (which the presenter can edit and keep there), or the right half of a Beamer page made with
  its notes on a second screen, as a picture.
-->
<script lang="ts">
  import type { DeckNotes } from "../../talk/deck";
  import type { PdfDeck } from "../../talk/pdfDeck.svelte";
  import { pictureWidth } from "../../slides/width";
  import { say, told } from "../../words/words";
  import SpeakerNotes from "../slides/SpeakerNotes.svelte";

  interface Props {
    notes: DeckNotes;
    /** The deck, when it is a PDF: to draw a half page and keep an edited note. */
    pdf: PdfDeck | null;
    /** The page shown, for a PDF. */
    page: number | null;
    /** The size of the letters, in pixels. */
    size: number;
  }
  let { notes, pdf, page, size }: Props = $props();

  /** The note of this page being written, if it is. The deck holds it, which outlives this view. */
  const draft = $derived(pdf?.draft && pdf.draft.page === page ? pdf.draft : null);
  /** The address of the picture of the right half of the page. */
  let half = $state<string | null>(null);
  /** How wide that half is shown. */
  let shown = $state(0);
  const wide = $derived(shown > 0 ? pictureWidth(shown) : 0);

  $effect(() => {
    const wanted = notes.kind === "page" ? notes.page : null;
    half = null;
    if (wanted === null || !pdf || wide === 0) return;
    let address: string | null = null;
    // Whether the effect ran again since: an answer that comes then is no longer wanted.
    let past = false;
    void pdf.picture(wanted, "Right", wide).then((view) => {
      if (!view || past) return;
      address = URL.createObjectURL(new Blob([view.svg], { type: "image/svg+xml" }));
      half = address;
    });
    return () => {
      past = true;
      if (address) URL.revokeObjectURL(address);
    };
  });

  // Another page keeps the note begun on the one before, as its button does. What could not be kept waits on its page.
  $effect(() => {
    if (pdf?.draft && pdf.draft.page !== page && pdf.draft.refused === null) void pdf.keepNote();
  });

  /** Drops what was written of the note. */
  function cancel(): void {
    if (pdf) pdf.draft = null;
  }

  /** The keys of the box are its own: a letter is no command of the talk, and Escape closes it and does not end the talk. */
  function keyDown(event: KeyboardEvent): void {
    event.stopPropagation();
    if (event.key !== "Escape") return;
    event.preventDefault();
    cancel();
  }
</script>

{#if notes.kind === "text"}
  <SpeakerNotes notes={notes.text} {size} />
{:else if notes.kind === "page"}
  <div class="half" data-notes-page bind:clientWidth={shown}>
    {#if half}<img src={half} alt={say("notes.title")} />{/if}
  </div>
{:else if notes.kind === "markdown"}
  <section class="markdown" aria-label={say("notes.title")} data-speaker-notes style:font-size="{size}px">
    {#if draft}
      <!-- svelte-ignore a11y_autofocus -->
      <textarea bind:value={draft.text} autofocus data-note-editor onkeydown={keyDown}></textarea>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="actions" onkeydown={keyDown}>
        <button type="button" onclick={() => void pdf?.keepNote()}>{say("talk.keepNote")}</button>
        <button type="button" onclick={cancel}>{say("talk.cancelNote")}</button>
        {#if draft.refused}<span class="failure" role="alert">{told(draft.refused)}</span>{/if}
      </div>
    {:else}
      {#if notes.text.trim() === ""}
        <p class="none">{say("talk.noNotes")}</p>
      {:else}
        {#each notes.text.split(/\n\s*\n/) as paragraph}
          <p>{paragraph}</p>
        {/each}
      {/if}
      {#if notes.editable}
        <button type="button" class="edit" onclick={() => page !== null && pdf?.beginNote(page)} data-tip={say("talk.editNote.help")}>
          {say("talk.editNote")}
        </button>
      {/if}
    {/if}
  </section>
{:else}
  <SpeakerNotes notes={null} {size} />
{/if}

<style>
  .half {
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--paper);
  }
  .half img {
    max-width: 100%;
    max-height: 100%;
  }
  .markdown {
    height: 100%;
    overflow-y: auto;
    padding: 12px 16px;
    line-height: 1.5;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
  }
  p {
    margin: 0 0 0.6em;
  }
  .none {
    color: var(--ink-soft);
  }
  textarea {
    flex: 1;
    min-height: 6em;
  }
  .actions {
    display: flex;
    gap: 6px;
    margin-top: 6px;
    font-size: 13px;
  }
  .edit {
    align-self: flex-start;
    margin-top: auto;
    font-size: var(--text-small);
  }
  .failure {
    color: var(--error);
  }
</style>
