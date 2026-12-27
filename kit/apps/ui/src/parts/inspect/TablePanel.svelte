<!--
  The panel of the table the caret is in: the alignment and the width of the column
  of the caret, the header rows, merged cells, and where the table goes.
-->
<script lang="ts">
  import { keptFields } from "../../document/kept.svelte";
  import type { Snippet } from "svelte";
  import type { OpenDocument } from "../../document/open.svelte";
  import { type Cell, mergeAt, type TableAction, tableCommand, widerMerge } from "../../document/tables";
  import type { Align } from "../../wire/Align";
  import type { Block } from "../../wire/Block";
  import type { Table } from "../../wire/Table";
  import type { Words } from "../../words/en";
  import { say } from "../../words/words";
  import Placement from "./Placement.svelte";

  interface Props {
    document: OpenDocument;
    block: Block;
    table: Table;
    /** The cell of the caret. */
    cell: Cell;
    /** Changes the block: `change` gets a copy to modify. */
    onchange: (change: (copy: Block) => void) => void;
    /** Called when the person is done in a field: the keyboard goes back to the pages. */
    onwent?: () => void;
    /** The field of the label, put at the end. */
    children: Snippet;
  }
  let { document, block, table, cell, onchange, onwent, children }: Props = $props();
  const kept = keptFields();

  const aligns: Record<Align, keyof Words> = {
    Left: "table.left",
    Center: "table.center",
    Right: "table.right",
  };
  const column = $derived(table.columns[cell.column]);
  const merged = $derived(mergeAt(table, cell));

  /** The buttons of the rows and the columns, two on a line, as in the Table menu. */
  const LINES: TableAction[] = ["rowAbove", "rowBelow", "columnLeft", "columnRight", "removeRow", "removeColumn"];
  /** Whether a row or a column can go: a table keeps one of each. */
  const may = (action: TableAction): boolean =>
    action === "removeRow" ? table.rows.length > 1 : action === "removeColumn" ? table.columns.length > 1 : true;

  /** Merges the cell of the caret with the next one, to the right or below. */
  function merge(way: "right" | "down"): void {
    const grown = widerMerge(table, cell, way);
    if (grown) document.run({ type: "MergeCells", value: { block: cell.block, merge: grown } });
    onwent?.();
  }
</script>

<h2>{say("inspector.table")}</h2>
{#if column}
  <label>
    <span>{say("table.align")}</span>
    <select
      value={column.align}
      onchange={(event) => {
        const align = event.currentTarget.value as Align;
        document.run({ type: "SetColumn", value: { block: cell.block, column: cell.column, to: { ...column, align } } });
        onwent?.();
      }}
    >
      {#each Object.entries(aligns) as [align, words]}
        <option value={align}>{say(words)}</option>
      {/each}
    </select>
  </label>
  <label>
    <span>{say("table.width")}</span>
    <input
      type="number"
      min="5"
      max="100"
      step="5"
      placeholder={say("table.widthHint")}
      {@attach kept(
        () => (!column || column.width === null ? "" : Math.round(column.width * 100)),
        (typed, place) => {
          // An empty field makes the column as wide as its content.
          const percent = Number.parseFloat(typed);
          const width = Number.isFinite(percent) ? Math.min(Math.max(percent, 5), 100) / 100 : null;
          const rank = Number(place);
          const to = table.columns[rank];
          if (to) document.run({ type: "SetColumn", value: { block: cell.block, column: rank, to: { ...to, width } } });
        },
        { of: () => String(cell.column) },
      )}
    />
  </label>
{/if}
<label>
  <span>{say("table.headerRows")}</span>
  <input
    type="number"
    min="0"
    max={table.rows.length}
    {@attach kept(() => table.header_rows, (typed) =>
      document.run({ type: "SetHeaderRows", value: { block: cell.block, rows: Number(typed) } }),
    )}
  />
</label>
<div class="buttons lines" role="group" aria-label={say("inspect.rowsAndColumns")}>
  {#each LINES as action (action)}
    <button
      type="button"
      data-table={action}
      disabled={!may(action)}
      onclick={() => {
        document.run(tableCommand(action, cell));
        onwent?.();
      }}
    >
      {say(action)}
    </button>
  {/each}
</div>
<div class="buttons" role="group" aria-label={say("table.cells")}>
  <button type="button" disabled={!widerMerge(table, cell, "right")} onclick={() => merge("right")}>
    {say("mergeRight")}
  </button>
  <button type="button" disabled={!widerMerge(table, cell, "down")} onclick={() => merge("down")}>
    {say("mergeDown")}
  </button>
  <button
    type="button"
    disabled={!merged}
    onclick={() => {
      if (merged) document.run({ type: "UnmergeCells", value: { block: cell.block, row: merged.row, column: merged.column } });
      onwent?.();
    }}
  >
    {say("splitCell")}
  </button>
</div>
<Placement attrs={block.attrs} onchange={(change) => onchange((copy) => change(copy.attrs))} />
{@render children()}

<style>
  /* Three narrow buttons on a line, two wider ones: each fits its words. */
  .buttons {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 4px;
  }
  .lines {
    grid-template-columns: 1fr 1fr;
  }
  .buttons button {
    padding-inline: 4px;
    white-space: nowrap;
  }
</style>
