<!--
  What is known of a picture wherever it is used: its caption and its credit; and whether the
  figure or the slide shows them here. The first belong to the file (`Metadata.pictures`), so the
  same words come back wherever the picture is; the two boxes are of this place alone.
-->
<script lang="ts">
  import { plainOf, textOf } from "../../document/plain";
  import { changeOf, infoOf } from "../../document/pictureInfo";
  import type { CreditPlace } from "../../wire/CreditPlace";
  import type { PictureChange } from "../../wire/PictureChange";
  import type { PictureInfo } from "../../wire/PictureInfo";
  import { say } from "../../words/words";

  interface Props {
    /** The file, as the figure or the slide names it. */
    file: string;
    /** What is known of the pictures; `null` until it is read. */
    pictures: PictureInfo[] | null;
    /** Whether words are printed under it here. */
    captioned: boolean;
    /** Where its credit is printed here. */
    credit: CreditPlace;
    /** Whether the credit can go elsewhere than under the picture: on a slide. */
    onSlide?: boolean;
    /** Called with a change of what is known of the picture. */
    onchange: (change: PictureChange) => void;
    /** Shows the caption here, or not. */
    oncaption: (shown: boolean) => void;
    /** Shows the credit at a place, or not. */
    oncredit: (place: CreditPlace) => void;
  }
  let { file, pictures, captioned, credit, onSlide = false, onchange, oncaption, oncredit }: Props = $props();

  const info = $derived(infoOf(pictures, file));
  const caption = $derived(plainOf(info.caption));
  const known = $derived(info.credit.author + info.credit.license + info.credit.link !== "");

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
  <label data-tip={say("picture.captionHint")}>
    <span>{say("picture.caption")}</span>
    {#if caption === null}
      <span class="empty">{say("picture.captionInSource")}</span>
    {:else}
      <textarea
        data-picture-caption
        rows={Math.min(4, Math.ceil((caption.length + 1) / 34))}
        value={caption}
        onchange={(event) => onchange(changeOf(file, { caption: textOf(event.currentTarget.value.replace(/\s*\n\s*/g, " ").trim()) }))}
      ></textarea>
    {/if}
  </label>
  <label class="keep check">
    <input
      type="checkbox"
      data-show-caption
      checked={captioned}
      disabled={!captioned && info.caption.length === 0}
      onchange={(event) => oncaption(event.currentTarget.checked)}
    />
    <span>{say("picture.showCaption")}</span>
  </label>
  {#each FIELDS as [field, words, example]}
    <label>
      <span>{say(words)}</span>
      <input
        data-picture-field={field}
        value={info.credit[field]}
        placeholder={say(example)}
        autocomplete="off"
        spellcheck="false"
        onchange={(event) => onchange(changeOf(file, { [field]: event.currentTarget.value.trim() }))}
      />
    </label>
  {/each}
  <label class="keep check">
    <input
      type="checkbox"
      data-show-credit
      checked={credit !== "Hidden"}
      disabled={credit === "Hidden" && !known}
      onchange={(event) => oncredit(event.currentTarget.checked ? "Under" : "Hidden")}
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
