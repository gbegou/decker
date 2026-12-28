<!--
  What a page does not show of the table being written: the edges of its cells, which are its
  header rows, and where its caption goes (that of a figure too). A click on the caption's place
  puts the caret there; the cells take the clicks of the page under them.
-->
<script lang="ts">
  import type { CaptionPlace } from "../wire/CaptionPlace";
  import type { CellPlace } from "../wire/CellPlace";
  import { say } from "../words/words";

  interface Props {
    cells: CellPlace[];
    caption: CaptionPlace | null;
    /** The rank of the page this is drawn on. */
    page: number;
    /** Pixels in a point. */
    scale: number;
    /** Where the caret is, in points: no word is written in its cell. */
    caret: { page: number; x: number; top: number } | null;
    /** Puts the caret in the caption. */
    oncaption: (block: number) => void;
  }
  let { cells, caption, page, scale, caret, oncaption }: Props = $props();

  /** Whether the caret is in a cell. */
  const holdsCaret = ({ place }: CellPlace): boolean =>
    caret !== null && caret.page === place.page && caret.x >= place.left && caret.x <= place.right && caret.top >= place.top && caret.top <= place.bottom;
</script>

{#each cells as cell}
  {#if cell.place.page === page}
    <div
      class="cell"
      class:header={cell.header}
      data-cell
      style:left="{cell.place.left * scale}px"
      style:top="{cell.place.top * scale}px"
      style:width="{(cell.place.right - cell.place.left) * scale}px"
      style:height="{(cell.place.bottom - cell.place.top) * scale}px"
    >
      {#if cell.header && cell.empty && !holdsCaret(cell)}<span>{say("table.headerHere")}</span>{/if}
    </div>
  {/if}
{/each}
{#if caption && caption.caret.page === page}
  <button
    type="button"
    class="caption"
    tabindex="-1"
    data-caption-place
    style:left="{caption.caret.x * scale}px"
    style:top="{caption.caret.top * scale}px"
    style:height="{(caption.caret.bottom - caption.caret.top) * scale}px"
    onmousedown={(event) => {
      event.preventDefault();
      event.stopPropagation();
    }}
    onclick={() => oncaption(caption.block)}
  >
    {say("caption.here")}
  </button>
{/if}

<style>
  .cell {
    position: absolute;
    box-sizing: border-box;
    /* An outline takes no room: two cells beside each other share theirs. */
    outline: 1px dotted color-mix(in srgb, var(--paper-ink) 35%, transparent);
    outline-offset: -0.5px;
    display: flex;
    align-items: center;
    overflow: hidden;
    pointer-events: none;
  }
  .header {
    background: color-mix(in srgb, var(--paper-accent) 8%, transparent);
  }
  span {
    padding-inline: 6px;
    font-size: 11px;
    white-space: nowrap;
    color: color-mix(in srgb, var(--paper-ink) 60%, transparent);
  }
  .caption {
    position: absolute;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    min-height: 0;
    padding: 0 8px;
    border: 0;
    background: transparent;
    font-size: 12px;
    white-space: nowrap;
    color: color-mix(in srgb, var(--paper-ink) 60%, transparent);
    cursor: text;
  }
  .caption:hover {
    background: color-mix(in srgb, var(--paper-accent) 12%, transparent);
  }
</style>
