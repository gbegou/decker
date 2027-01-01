<!--
  What is known of a picture wherever it is used: its caption and its credit; and whether the
  figure or the slide shows them here. The first belong to the file (`Metadata.pictures`), so the
  same words come back wherever the picture is; the two boxes are of this place alone.
-->
<script lang="ts">
  import { isDrawing } from "../../document/drawing";
  import { keptFields, unsentFields } from "../../document/kept.svelte";
  import { plainOf, textOf } from "../../document/plain";
  import { changeOf, infoOf, offered, offerWords, type PictureCalls } from "../../document/pictureInfo";
  import type { CreditPlace } from "../../wire/CreditPlace";
  import type { PictureChange } from "../../wire/PictureChange";
  import type { Text } from "../../wire/Text";
  import type { PictureInfo } from "../../wire/PictureInfo";
  import { say } from "../../words/words";
  import WrappedField from "../WrappedField.svelte";
  import PictureLibrary from "./PictureLibrary.svelte";

  interface Props {
    /** The file, as the figure or the slide names it. */
    file: string;
    /** What is known of the pictures; `null` until it is read. */
    pictures: PictureInfo[] | null;
    /** The caption printed under it here; empty for none. */
    printed: Text;
    /** Where its credit is printed here. */
    credit: CreditPlace;
    /** Whether the credit can go elsewhere than under the picture: on a slide. */
    onSlide?: boolean;
    /** Its alt text here, which goes to the library with it. */
    alt: string;
    /** Asks about it: the document or presentation it is in. */
    calls: PictureCalls;
    /** Called with a change of what is known of the picture. */
    onchange: (change: PictureChange) => void;
    /** Shows the caption here, or not. */
    oncaption: (shown: boolean) => void;
    /** Shows the credit at a place, or not. */
    oncredit: (place: CreditPlace) => void;
  }
  let { file, pictures, printed, credit, onSlide = false, alt, calls, onchange, oncaption, oncredit }: Props = $props();
  const kept = keptFields();
  const unsent = unsentFields();

  const info = $derived(infoOf(pictures, file));
  const caption = $derived(plainOf(info.caption));

  /** The characters in the fields now: a box can be ticked as soon as there is something to show. */
  const typed: Record<"caption" | "author" | "license" | "link", string> = $state({ caption: "", author: "", license: "", link: "" });
  const known = $derived((typed.author + typed.license + typed.link).trim() !== "");
  const worded = $derived(caption === null || typed.caption.trim() !== "");

  /** What the file says of itself; a photograph often names its author. */
  let said = $state<{ file: string; info: PictureInfo | null } | null>(null);
  $effect(() => {
    const asked = file;
    // Nothing is offered when it cannot be read: the fields are there all the same.
    calls.pictureSays(asked).then(
      (info) => (said = { file: asked, info }),
      () => (said = null),
    );
  });
  const offer = $derived(pictures && said?.file === file ? offered(info, said.info) : null);

  /** The fields of the credit, in order. */
  const FIELDS = [
    ["author", "picture.credit", "picture.creditExample"],
    ["license", "picture.license", "picture.licenseExample"],
    ["link", "picture.link", "picture.linkExample"],
  ] as const;

  /** The places a credit has on a slide. */
  const PLACES = [
    ["Under", "picture.under"],
    ["Corner", "picture.corner"],
    ["Footer", "picture.footer"],
  ] as const;
</script>

<div class="known" data-picture-credit>
  {#if offer}
    <div class="offer" data-picture-offer>
      <p>{say("picture.fileSays", { words: offerWords(offer) })}</p>
      <button type="button" onclick={() => onchange(changeOf(file, offer))}>{say("picture.fillFromFile")}</button>
    </div>
  {/if}
  <label data-tip={say("picture.captionHint")}>
    <span>{say("picture.caption")}</span>
    {#if caption === null}
      <span class="empty">{say("picture.captionInSource")}</span>
    {:else}
      <textarea
        data-picture-caption
        rows={Math.min(4, Math.ceil((typed.caption.length + 1) / 34))}
        {@attach kept(
          () => caption,
          (words, of) => onchange(changeOf(of, { caption: textOf(words.replace(/\s*\n\s*/g, " ").trim()) })),
          { of: () => file, seen: (now) => (typed.caption = now) },
        )}
      ></textarea>
    {/if}
  </label>
  <label class="keep check">
    <input
      type="checkbox"
      data-show-caption
      checked={printed.length > 0}
      disabled={printed.length === 0 && !worded}
      onchange={(event) => {
        // What the fields hold goes first: it is what the box shows.
        unsent.send();
        oncaption(event.currentTarget.checked);
      }}
    />
    <span>{say("picture.showCaption")}</span>
  </label>
  {#each FIELDS as [field, words, example]}
    <label>
      <span>{say(words)}</span>
      <WrappedField
        long={info.credit[field]}
        data-picture-field={field}
        placeholder={say(example)}
        autocomplete="off"
        spellcheck="false"
        {@attach kept(
          () => info.credit[field],
          (words, of) => onchange(changeOf(of, { [field]: words.trim() })),
          { of: () => file, seen: (now) => (typed[field] = now) },
        )}
      />
    </label>
  {/each}
  <label class="keep check">
    <input
      type="checkbox"
      data-show-credit
      checked={credit !== "Hidden"}
      disabled={credit === "Hidden" && !known}
      onchange={(event) => {
        unsent.send();
        oncredit(event.currentTarget.checked ? "Under" : "Hidden");
      }}
    />
    <span>{say("picture.showCredit")}</span>
  </label>
  {#if onSlide && credit !== "Hidden"}
    <label>
      <span>{say("picture.creditPlace")}</span>
      <select data-credit-place value={credit} onchange={(event) => oncredit(event.currentTarget.value as CreditPlace)}>
        {#each PLACES as [place, words]}
          <option value={place}>{say(words)}</option>
        {/each}
      </select>
    </label>
  {/if}
  <!-- A drawing is a folder of the document, not a file a library can hold. -->
  {#if !isDrawing(file)}
    <!-- What was said of one picture is not said of the next. -->
    {#key file}<PictureLibrary {file} {info} texts={{ alt, caption: printed }} {calls} ontake={(change) => onchange(changeOf(file, change.caption ? { ...change, printed } : change))} />{/key}
  {/if}
</div>

<style>
  .known {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .known > label:not(.keep) {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .known > label:not(.keep) > span:first-child {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .offer {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    margin-bottom: 4px;
  }
  .offer p {
    margin: 0;
    overflow-wrap: anywhere;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  textarea {
    resize: vertical;
  }
  .keep {
    display: flex;
    flex-direction: row;
    align-items: center;
    gap: 6px;
    margin-bottom: 4px;
  }
</style>
