<!--
  A picture and the person's library of pictures: whether it is there, what the library says otherwise of it, and the
  button that sends it.

  A document has its own copy of the words, so a caption corrected in the library later is not that of the document.
  What the library says otherwise is shown here for the person to take, or not: it is a line in the panel and no alarm,
  since a caption often differs on purpose. The library too is never changed without a word: when it has the picture and
  says something else, sending asks first.
-->
<script lang="ts">
  import { libraryOffer, offerWords, type PictureCalls } from "../../document/pictureInfo";
  import { unsentFields } from "../../document/kept.svelte";
  import type { KeptPicture } from "../../wire/KeptPicture";
  import type { PictureChange } from "../../wire/PictureChange";
  import type { PictureInfo } from "../../wire/PictureInfo";
  import type { PictureThere } from "../../wire/PictureThere";
  import type { TextsHere } from "../../wire/TextsHere";
  import { untrack } from "svelte";
  import { say, told } from "../../words/words";

  interface Props {
    /** The file, as the document names it. */
    file: string;
    /** What the document knows of it. */
    info: PictureInfo;
    /** Its alt text and the caption printed under it, here. */
    texts: TextsHere;
    calls: PictureCalls;
    /** Takes what the library says into the document. */
    ontake: (change: Partial<PictureChange>) => void;
  }
  let { file, info, texts, calls, ontake }: Props = $props();
  const unsent = unsentFields();

  /** What the library says of it; `null` when it is not there. */
  let there: PictureThere | null = $state.raw(null);
  /** What became of it when it was sent last. */
  let kept: KeptPicture | null = $state.raw(null);
  let failed = $state("");
  const offer = $derived(libraryOffer(there));

  // Asked again when the document or the library says something else of it. The text of what is known is compared: a
  // new page of the document makes the same words anew.
  const known = $derived(JSON.stringify([info, texts.caption]));
  $effect(() => {
    void [known, calls.libraryRevision, kept];
    let late = false;
    calls.pictureThere(file, untrack(() => texts.caption)).then(
      (found) => late || (there = found),
      // The library cannot be asked: the picture is of use without it.
      () => late || (there = null),
    );
    return () => (late = true);
  });

  async function send(replace: boolean): Promise<void> {
    // What the fields hold goes first: it is what is sent.
    unsent.send();
    failed = "";
    try {
      kept = await calls.sendPicture(file, texts, replace);
    } catch (error) {
      failed = told(error instanceof Error ? error.message : String(error));
    }
  }

  function take(): void {
    if (!offer) return;
    // A word typed and not sent yet would be written over what is taken.
    unsent.send();
    kept = null;
    ontake(offer);
  }
</script>

<div class="library" data-picture-library>
  {#if kept && kept.differ.length > 0}
    <div class="notice" role="alert">
      <p>{say("picture.differs", { fields: kept.differ.map((field) => say(`picture.field.${field}`)).join(", ") })}</p>
      <button type="button" onclick={() => void send(true)}>{say("picture.replaceThere")}</button>
      <button type="button" onclick={() => (kept = null)}>{say("picture.keepThere")}</button>
    </div>
  {:else}
    {#if offer}
      <p class="said" data-library-offer>{say("picture.librarySays", { words: offerWords(offer) })}</p>
      <button type="button" onclick={take}>{say("picture.useLibrary")}</button>
    {/if}
    <button type="button" onclick={() => void send(false)}>{say("picture.send")}</button>
    {#if kept}
      <span class="said" role="status">{say(`picture.sent.${kept.how}`)}</span>
    {:else if there && !offer}
      <span class="said">{say("picture.inLibrary")}</span>
    {/if}
  {/if}
  {#if failed}<p class="failed" role="alert">{failed}</p>{/if}
</div>

<style>
  .library {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .notice {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 8px 10px;
    border-radius: var(--radius);
    background: var(--warning-soft);
  }
  .notice p {
    flex-basis: 100%;
  }
  p.said {
    flex-basis: 100%;
    margin: 0;
    overflow-wrap: anywhere;
  }
  .said {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .failed {
    color: var(--error);
    font-size: var(--text-small);
  }
</style>
