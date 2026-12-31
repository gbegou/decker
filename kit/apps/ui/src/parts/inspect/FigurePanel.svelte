<!--
  The panel of a figure: its pictures (several make panels (a), (b)…), what each shows
  for those who cannot see it, its crop, the width of the figure and where it goes.
-->
<script lang="ts">
  import { keptFields } from "../../document/kept.svelte";
  import type { Snippet } from "svelte";
  import { isDrawing } from "../../document/drawing";
  import { cropField, cropWith, percentOf, pictureOf, shareOf, SIDES } from "../../document/figures";
  import type { Block } from "../../wire/Block";
  import type { Figure } from "../../wire/Figure";
  import type { KeptPicture } from "../../wire/KeptPicture";
  import type { LabelHints } from "../../wire/LabelHints";
  import type { Picture } from "../../wire/Picture";
  import { say } from "../../words/words";
  import type { PictureChange } from "../../wire/PictureChange";
  import type { PictureInfo } from "../../wire/PictureInfo";
  import LabelField from "./LabelField.svelte";
  import PictureCredit from "./PictureCredit.svelte";
  import Placement from "./Placement.svelte";

  interface Props {
    block: Block;
    figure: Figure;
    /** Changes the block: `change` gets a copy to modify. */
    onchange: (change: (copy: Block) => void) => void;
    /** The labels decker would give; `null` until they are known. */
    hints: LabelHints | null;
    /** Changes the label of a panel. */
    onlabel: (label: string | null, picture: number) => void;
    /** What is known of the pictures of the document; `null` until it is read. */
    pictures: PictureInfo[] | null;
    /** Asks what the file of a picture says of itself. */
    says: (file: string) => Promise<PictureInfo | null>;
    /** Sends a picture to the person's library, with its alt text. */
    onsend: (file: string, alt: string, replace: boolean) => Promise<KeptPicture | null>;
    /** Changes what is known of a picture. */
    oninfo: (change: PictureChange) => void;
    /** Shows the caption of a picture of the figure, or not. */
    oncaption: (picture: number, shown: boolean) => void;
    /** Opens a drawing on the canvas; without it, drawings have no button. */
    ondrawing?: (source: string) => void;
    /** Asks for a picture and makes it part of the document; gives its path. */
    onaddpicture?: () => Promise<string | null>;
    /** The field of the label of the figure, put at the end. */
    children: Snippet;
  }
  let { block, figure, onchange, hints, onlabel, pictures, says, onsend, oninfo, oncaption, ondrawing, onaddpicture, children }: Props = $props();
  const kept = keptFields();

  /** Changes one picture of the figure. */
  function changePicture(rank: number, change: (picture: Picture) => void): void {
    onchange((copy) => {
      const picture = copy.kind.type === "Figure" ? copy.kind.value.pictures[rank] : undefined;
      if (picture) change(picture);
    });
  }

  /** Adds a panel with a picture the person chooses. */
  async function addPanel(): Promise<void> {
    const source = await onaddpicture?.();
    if (!source) return;
    onchange((copy) => {
      if (copy.kind.type === "Figure") copy.kind.value.pictures.push(pictureOf(source));
    });
  }

  /** The letter of a panel: (a), (b)… */
  const letter = (rank: number): string => String.fromCharCode(97 + rank);
</script>

<h2>{say("inspector.figure")}</h2>
{#each figure.pictures as picture, rank}
  <fieldset data-figure-panel class="panel" aria-label={say("figure.panel", { letter: letter(rank) })}>
    {#if figure.pictures.length > 1}
      <legend>{say("figure.panel", { letter: letter(rank) })}</legend>
    {/if}
    <p class="keys">{picture.source}</p>
    {#if ondrawing && isDrawing(picture.source)}
      <button type="button" data-action="edit-drawing" onclick={() => ondrawing(picture.source)}>
        {say("editDrawing")}
      </button>
    {/if}
    <label>
      <span>{say("figure.alt")}</span>
      <input
        placeholder={say("figure.altHint")}
        {@attach kept(() => picture.alt, (alt) => changePicture(rank, (changed) => (changed.alt = alt)))}
      />
    </label>
    {#if pictures}
      <PictureCredit
        file={picture.source}
        {pictures}
        {says}
        onsend={(file, replace) => onsend(file, picture.alt, replace)}
        captioned={(figure.pictures.length > 1 ? picture.caption : figure.caption).length > 0}
        credit={picture.credit}
        onchange={oninfo}
        oncaption={(shown) => oncaption(rank, shown)}
        oncredit={(place) => changePicture(rank, (changed) => (changed.credit = place))}
      />
    {/if}
    <div class="crop" role="group" aria-label={say("figure.crop")}>
      <span>{say("figure.crop")}</span>
      {#each SIDES as side}
        <label class="side">
          <span>{say(`figure.${side}`)}</span>
          <input
            type="number"
            min="0"
            step="any"
            placeholder="0"
            {@attach kept(() => cropField(picture.crop, side), (typed) =>
              changePicture(rank, (changed) => (changed.crop = cropWith(changed.crop, side, typed))),
            )}
          />
        </label>
      {/each}
    </div>
    {#if figure.pictures.length > 1}
      <label>
        <span>{say("figure.panelWidth")}</span>
        <input
          type="number"
          min="5"
          max="100"
          step="5"
          placeholder={say("figure.widthHint")}
          {@attach kept(() => percentOf(picture.width), (typed) =>
            changePicture(rank, (changed) => (changed.width = shareOf(typed))),
          )}
        />
      </label>
      <LabelField
        name={say("figure.panelLabel")}
        label={picture.label}
        hint={hints?.panels[rank]}
        onchange={(label) => onlabel(label, rank)}
      />
      <button
        type="button"
        onclick={() =>
          onchange((copy) => {
            if (copy.kind.type === "Figure") copy.kind.value.pictures.splice(rank, 1);
          })}
      >
        {say("figure.removePanel")}
      </button>
    {/if}
  </fieldset>
{/each}
{#if onaddpicture}
  <button type="button" onclick={() => void addPanel()}>{say("figure.addPanel")}</button>
{/if}
<label>
  <span>{say("figure.width")}</span>
  <input
    type="number"
    min="5"
    max="100"
    step="5"
    placeholder={say("figure.widthHint")}
    {@attach kept(() => percentOf(figure.width), (typed) =>
      onchange((copy) => {
        if (copy.kind.type === "Figure") copy.kind.value.width = shareOf(typed);
      }),
    )}
  />
</label>
<Placement attrs={block.attrs} onchange={(change) => onchange((copy) => change(copy.attrs))} />
{@render children()}

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding: 6px 0;
    border: 0;
    border-top: 1px solid var(--line);
    min-width: 0;
  }
  .crop {
    display: grid;
    /* Two a line: the name of a side is never cut, nor the number under it. */
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 6px;
  }
  .crop > span {
    grid-column: 1 / -1;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .crop input {
    box-sizing: border-box;
    width: 100%;
    min-width: 0;
  }
  .keys {
    font-family: var(--mono);
    font-size: var(--text-small);
    overflow-wrap: anywhere;
  }
  button {
    align-self: flex-start;
  }
</style>
