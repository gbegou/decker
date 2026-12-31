<!--
  What the library knows of one picture: its caption, its credit, its alt text, its keywords. Each field is saved when it is
  left (`document/kept.svelte.ts`), as in the panels of a document: there is no form to save or to cancel, and Undo.
-->
<script lang="ts">
  import { keptFields } from "$ui/document/kept.svelte";
  import type { OpenLibrary } from "$ui/library/open.svelte";
  import KeywordChips from "$ui/parts/bibliography/KeywordChips.svelte";
  import type { KeywordCount } from "$ui/wire/KeywordCount";
  import type { PictureRow } from "$ui/wire/PictureRow";
  import type { PictureTexts } from "$ui/wire/PictureTexts";
  import { say } from "$ui/words/words";
  import SmallPicture from "./SmallPicture.svelte";

  interface Props {
    library: OpenLibrary;
    picture: PictureRow;
    /** Every keyword in use, the most used first. */
    known: KeywordCount[];
    /** Whether a document is open to insert it in. */
    mayInsert: boolean;
    /** Says something else of the picture with this file. */
    onset: (file: string, texts: PictureTexts) => void;
    oninsert: () => void;
    onremove: () => void;
  }
  let { library, picture, known, mayInsert, onset, oninsert, onremove }: Props = $props();
  const kept = keptFields();

  const NOTHING: PictureTexts = { caption: null, credit: null, license: null, link: null, alt: null, keywords: null };

  /** The fields, in order: what each is, its name, an example of it. */
  const FIELDS = [
    ["caption", "picture.caption", null],
    ["credit", "picture.credit", "picture.creditExample"],
    ["license", "picture.license", "picture.licenseExample"],
    ["link", "picture.link", "picture.linkExample"],
    ["alt", "pictures.alt", null],
  ] as const;
</script>

<article aria-label={picture.file}>
  <SmallPicture {library} file={picture.file} missing={picture.missing} />
  <p class="file">{picture.file}</p>
  <div class="tools">
    <button type="button" class="main" disabled={!mayInsert || picture.missing} onclick={oninsert}>{say("manager.insert")}</button>
    <button type="button" onclick={onremove}>{say("pictures.remove")}</button>
  </div>
  {#each FIELDS as [field, name, example] (field)}
    <label>
      <span>{say(name)}</span>
      <textarea
        rows={field === "caption" || field === "alt" ? 2 : 1}
        placeholder={example ? say(example) : undefined}
        spellcheck={field === "caption" || field === "alt"}
        {@attach kept(
          () => picture[field],
          (typed, of) => onset(of, { ...NOTHING, [field]: typed }),
          { of: () => picture.file },
        )}
      ></textarea>
    </label>
  {/each}
  <div class="field">
    <span>{say("manager.keywords")}</span>
    <KeywordChips items={picture.keywords} {known} onchange={(keywords) => onset(picture.file, { ...NOTHING, keywords })} />
  </div>
</article>

<style>
  article {
    display: flex;
    flex-direction: column;
    gap: 10px;
    width: 100%;
    --picture-height: 200px;
  }
  .file {
    overflow-wrap: anywhere;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  label,
  .field {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  label > span,
  .field > span {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  textarea {
    resize: vertical;
  }
</style>
