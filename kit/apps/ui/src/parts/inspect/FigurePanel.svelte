<!--
  The panel of a figure: its pictures (several make panels (a), (b)…), what each shows
  for those who cannot see it, its crop, the width of the figure and where it goes.
-->
<script lang="ts">
  import { isDrawing } from "../../document/drawing";
  import { cropField, cropWith, panelOf, SIDES } from "../../document/figures";
  import type { Block } from "../../wire/Block";
  import type { Figure } from "../../wire/Figure";
  import type { Picture } from "../../wire/Picture";
  import { say } from "../../words/words";
  import Placement from "./Placement.svelte";

  interface Props {
    block: Block;
    figure: Figure;
    /** Changes the block: `change` gets a copy to modify. */
    onchange: (change: (copy: Block) => void) => void;
    /** Opens a drawing on the canvas; without it, drawings have no button. */
    ondrawing?: (source: string) => void;
    /** Asks for a picture and makes it part of the document; gives its path. */
    onaddpicture?: () => Promise<string | null>;
  }
  let { block, figure, onchange, ondrawing, onaddpicture }: Props = $props();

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
      if (copy.kind.type === "Figure") copy.kind.value.pictures.push(panelOf(source));
    });
  }

  /** The letter of a panel: (a), (b)… */
  const letter = (rank: number): string => String.fromCharCode(97 + rank);
</script>

<h2>{say("inspector.figure")}</h2>
{#each figure.pictures as picture, rank}
  <fieldset class="panel" aria-label={say("figure.panel", { letter: letter(rank) })}>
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
        value={picture.alt}
        onchange={(event) => {
          const alt = event.currentTarget.value;
          changePicture(rank, (changed) => (changed.alt = alt));
        }}
      />
    </label>
    <div class="crop" role="group" aria-label={say("figure.crop")}>
      <span>{say("figure.crop")}</span>
      {#each SIDES as side}
        <input
          type="number"
          min="0"
          step="any"
          aria-label={say(`figure.${side}`)}
          placeholder={say(`figure.${side}`)}
          value={cropField(picture.crop, side)}
          onchange={(event) => {
            const typed = event.currentTarget.value;
            changePicture(rank, (changed) => (changed.crop = cropWith(changed.crop, side, typed)));
          }}
        />
      {/each}
    </div>
    {#if figure.pictures.length > 1}
      <label>
        <span>{say("figure.panelLabel")}</span>
        <input
          value={picture.label ?? ""}
          spellcheck="false"
          onchange={(event) => {
            const label = event.currentTarget.value.trim() || null;
            changePicture(rank, (changed) => (changed.label = label));
          }}
        />
      </label>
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
    value={figure.width === null ? "" : Math.round(figure.width * 100)}
    placeholder={say("figure.widthHint")}
    onchange={(event) => {
      // An empty field gives the width back to the layout.
      const percent = event.currentTarget.valueAsNumber;
      onchange((copy) => {
        if (copy.kind.type === "Figure") {
          copy.kind.value.width = Number.isFinite(percent) ? Math.min(Math.max(percent, 5), 100) / 100 : null;
        }
      });
    }}
  />
</label>
<Placement attrs={block.attrs} hint="figure.labelHint" onchange={(change) => onchange((copy) => change(copy.attrs))} />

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
  legend {
    padding: 0;
    color: var(--ink-soft);
  }
  .crop {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 4px;
  }
  .crop span {
    grid-column: 1 / -1;
    color: var(--ink-soft);
  }
  .crop input {
    min-width: 0;
  }
  .keys {
    margin: 0;
    font-family: ui-monospace, "SF Mono", Menlo, Consolas, monospace;
  }
  button {
    align-self: flex-start;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--paper-ink);
    padding: 3px 10px;
    cursor: pointer;
  }
</style>
