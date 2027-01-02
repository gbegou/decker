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

  /** The text being edited; `null` while the note is only read. */
  let editing = $state<string | null>(null);
  /** Why the note could not be kept. */
  let failure = $state<string | null>(null);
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

  // Another page drops the edit begun on the one before.
  $effect(() => {
    void page;
    editing = null;
    failure = null;
  });

  /** The keys of the box are its own: a letter is no command of the talk, and Escape closes it and does not end the talk. */
  function keyDown(event: KeyboardEvent): void {
    event.stopPropagation();
    if (event.key !== "Escape") return;
    event.preventDefault();
    editing = null;
  }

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
  <div class="half" data-notes-page bind:clientWidth={shown}>
    {#if half}<img src={half} alt={say("notes.title")} />{/if}
  </div>
{:else if notes.kind === "markdown"}
  <section class="markdown" aria-label={say("notes.title")} data-speaker-notes style:font-size="{size}px">
    {#if editing !== null}
      <!-- svelte-ignore a11y_autofocus -->
      <textarea bind:value={editing} autofocus data-note-editor onkeydown={keyDown}></textarea>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="actions" onkeydown={keyDown}>
        <button type="button" onclick={keep}>{say("talk.keepNote")}</button>
        <button type="button" onclick={() => (editing = null)}>{say("talk.cancelNote")}</button>
        {#if failure}<span class="failure" role="alert">{told(failure)}</span>{/if}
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
        <button type="button" class="edit" onclick={() => (editing = notes.text)} data-tip={say("talk.editNote.help")}>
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
