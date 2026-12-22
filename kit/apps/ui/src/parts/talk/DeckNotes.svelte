<!--
  The speaker's notes of the slide shown, whatever the deck: the notes of a decker slide
  (`SpeakerNotes`, with their styles), the note of a page of a PDF from the file beside it
  (which the presenter can edit and keep there), or the right half of a Beamer page made with
  its notes on a second screen, as a picture.
-->
<script lang="ts">
  import type { DeckNotes } from "../../talk/deck";
  import type { PdfDeck } from "../../talk/pdfDeck.svelte";
  import { say } from "../../words/words";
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

  /** The text being edited; `null` while the note is only read. */
  let editing = $state<string | null>(null);
  /** Why the note could not be kept. */
  let failure = $state<string | null>(null);
  /** The address of the picture of the right half of the page. */
  let half = $state<string | null>(null);

  $effect(() => {
    const wanted = notes.kind === "page" ? notes.page : null;
    half = null;
    if (wanted === null || !pdf) return;
    let address: string | null = null;
    void pdf.picture(wanted, "Right").then((view) => {
      if (!view || page !== wanted) return;
      address = URL.createObjectURL(new Blob([view.svg], { type: "image/svg+xml" }));
      half = address;
    });
    return () => {
      if (address) URL.revokeObjectURL(address);
    };
  });

  // Another page drops the edit begun on the one before.
  $effect(() => {
    void page;
    editing = null;
    failure = null;
  });

  async function keep(): Promise<void> {
    if (editing === null || !pdf || page === null) return;
    try {
      await pdf.setNote(page, editing);
      editing = null;
      failure = null;
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
    }
  }
</script>

{#if notes.kind === "text"}
  <SpeakerNotes notes={notes.text} {size} />
{:else if notes.kind === "page"}
  <div class="half" data-notes-page>
    {#if half}<img src={half} alt={say("notes.title")} />{/if}
  </div>
{:else if notes.kind === "markdown"}
  <section class="markdown" aria-label={say("notes.title")} data-speaker-notes style:font-size="{size}px">
    {#if editing !== null}
      <!-- svelte-ignore a11y_autofocus -->
      <textarea bind:value={editing} autofocus data-note-editor onkeydown={(event) => event.stopPropagation()}></textarea>
      <div class="actions">
        <button type="button" onclick={keep}>{say("talk.keepNote")}</button>
        <button type="button" onclick={() => (editing = null)}>{say("talk.cancelNote")}</button>
        {#if failure}<span class="failure" role="alert">{failure}</span>{/if}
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
        <button type="button" class="edit" onclick={() => (editing = notes.text)} title={say("talk.editNote.help")}>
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
    padding: 8px 14px;
    line-height: 1.45;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
  }
  p {
    margin: 0 0 0.6em;
    white-space: pre-wrap;
  }
  .none {
    color: var(--ink-soft);
  }
  textarea {
    flex: 1;
    min-height: 6em;
    font: inherit;
    resize: none;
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
    font-size: 12px;
  }
  .failure {
    color: var(--error);
  }
</style>
