<!--
  The cell of a table the caret is in: its colour, the width and the alignment of its
  column, and the buttons that join it to its neighbours. With no caret in the table, it
  says how to get there.
-->
<script lang="ts">
  import { colorOf, GREY, hexOf } from "../../document/fields";
  import type { CellPlace } from "../../document/tables";
  import { cellCommand, type CellAction } from "../../slides/tables";
  import type { Align } from "../../wire/Align";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import type { TableBox } from "../../wire/TableBox";
  import { say } from "../../words/words";

  interface Props {
    box: TableBox;
    /** The cell of the caret; `null` when it is not in the table. */
    cell: CellPlace | null;
    /** Runs a command on the table. */
    run: (command: SlideCommand) => void;
  }
  let { box, cell, run }: Props = $props();

  const column = $derived(cell ? box.table.columns[cell.column] : undefined);
  const color = $derived(box.fills.find((fill) => fill.row === cell?.row && fill.column === cell.column)?.color ?? null);

  /** The buttons that join cells and split them. */
  const JOINS: { action: CellAction; words: "mergeRight" | "mergeDown" | "splitCell" }[] = [
    { action: "mergeRight", words: "mergeRight" },
    { action: "mergeDown", words: "mergeDown" },
    { action: "splitCell", words: "splitCell" },
  ];

  /** The width typed, in percent of the table, as a share; an empty field takes what the others leave. */
  function widthOf(typed: string): number | null {
    const percent = Number.parseFloat(typed);
    return Number.isFinite(percent) ? Math.min(Math.max(percent, 1), 100) / 100 : null;
  }
</script>

<section aria-label={say("cell.title")} data-cell={cell ? `${cell.row},${cell.column}` : ""}>
  <h3>{say("cell.title")}</h3>
  {#if cell && column}
    {@const at = cell}
    <div class="color">
      <label>
        <input
          type="checkbox"
          data-cell-filled
          checked={color !== null}
          onchange={(event) => run({ type: "FillCell", value: { ...at, color: event.currentTarget.checked ? GREY : null } })}
        />
        {say("cell.color")}
      </label>
      {#if color}
        <input
          type="color"
          data-cell-color
          aria-label={say("cell.color")}
          value={hexOf(color)}
          onchange={(event) => run({ type: "FillCell", value: { ...at, color: colorOf(event.currentTarget.value) } })}
        />
      {/if}
    </div>
    <label class="field">
      <span>{say("cell.width")}</span>
      <input
        type="number"
        min="1"
        max="100"
        data-cell-width
        value={column.width === null ? "" : Math.round(column.width * 100)}
        placeholder={say("cell.widthHint")}
        onchange={(event) =>
          run({ type: "SetColumn", value: { column: at.column, to: { ...column, width: widthOf(event.currentTarget.value) } } })}
      />
    </label>
    <label class="field">
      <span>{say("table.align")}</span>
      <select
        data-cell-align
        value={column.align}
        onchange={(event) =>
          run({ type: "SetColumn", value: { column: at.column, to: { ...column, align: event.currentTarget.value as Align } } })}
      >
        <option value="Left">{say("table.left")}</option>
        <option value="Center">{say("table.center")}</option>
        <option value="Right">{say("table.right")}</option>
      </select>
    </label>
    <div class="joins">
      {#each JOINS as { action, words }}
        {@const command = cellCommand(action, box, at)}
        <button type="button" data-cell-join={action} disabled={!command} title={say(`${words}.help`)} onclick={() => command && run(command)}>
          {say(words)}
        </button>
      {/each}
    </div>
  {:else}
    <p>{say("cell.none")}</p>
  {/if}
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  h3 {
    margin: 0;
    font-size: inherit;
    font-weight: 600;
  }
  p {
    margin: 0;
    color: var(--ink-soft);
  }
  .color {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 26px;
  }
  .color label {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--ink-soft);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .field span {
    color: var(--ink-soft);
  }
  .field input,
  .field select {
    padding: 5px 7px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--paper-ink);
    font: inherit;
  }
  .joins {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  button {
    padding: 3px 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
    color: var(--ink);
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
