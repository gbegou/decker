<!--
  The cell of a table the caret is in: its color, the width and the alignment of its
  column, the height of its row, the lists in it, and the buttons that join it to its neighbors. With no caret in the table, it
  says how to get there.
-->
<script lang="ts">
    import { keptFields } from "../../document/kept.svelte";
  import type { CellPlace } from "../../document/tables";
  import { cellCommand, type CellAction } from "../../slides/tables";
  import type { Align } from "../../wire/Align";
  import type { ParagraphChange } from "../../wire/ParagraphChange";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import type { TableBox } from "../../wire/TableBox";
  import { say } from "../../words/words";
  import ColorField from "../ColorField.svelte";

  interface Props {
    box: TableBox;
    /** The cell of the caret; `null` when it is not in the table. */
    cell: CellPlace | null;
    /** Runs a command on the table. */
    run: (command: SlideCommand) => void;
  }
  let { box, cell, run }: Props = $props();
  const kept = keptFields();

  const column = $derived(cell ? box.table.columns[cell.column] : undefined);
  const color = $derived(box.fills.find((fill) => fill.row === cell?.row && fill.column === cell.column)?.color ?? null);

  /** The buttons that join cells and split them. */
  const JOINS: { action: CellAction; words: "mergeRight" | "mergeDown" | "splitCell" }[] = [
    { action: "mergeRight", words: "mergeRight" },
    { action: "mergeDown", words: "mergeDown" },
    { action: "splitCell", words: "splitCell" },
  ];

  /** What makes the lines selected in the cell points of a list, or takes them out of it. */
  const LISTS: { words: "cell.bullets" | "cell.numbers" | "cell.noList"; change: ParagraphChange }[] = [
    { words: "cell.bullets", change: { type: "Bullet", value: 0 } },
    { words: "cell.numbers", change: { type: "Numbers", value: "1." } },
    { words: "cell.noList", change: { type: "Bullet", value: null } },
  ];

  /** The width or the height typed, in percent of the table, as a share; an empty field takes what the others leave. */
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
          onchange={(event) => run({ type: "FillCell", value: { ...at, color: event.currentTarget.checked ? "accent" : null } })}
        />
        {say("cell.color")}
      </label>
      {#if color}
        <span data-cell-color>
          <ColorField value={color} label={say("cell.color")} onchange={(chosen) => run({ type: "FillCell", value: { ...at, color: chosen } })} />
        </span>
      {/if}
    </div>
    <label class="field">
      <span>{say("cell.width")}</span>
      <input
        type="number"
        min="1"
        max="100"
        data-cell-width
        placeholder={say("cell.widthHint")}
        {@attach kept(
          () => (!column || column.width === null ? "" : Math.round(column.width * 100)),
          (typed, place) => {
            const to = box.table.columns[Number(place)];
            if (to) run({ type: "SetColumn", value: { column: Number(place), to: { ...to, width: widthOf(typed) } } });
          },
          { of: () => String(cell?.column ?? 0) },
        )}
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
    <label class="field">
      <span>{say("cell.height")}</span>
      <input
        type="number"
        min="1"
        max="99"
        data-cell-height
        placeholder={say("cell.heightHint")}
        {@attach kept(
          () => (cell && box.heights[cell.row] !== undefined ? Math.round((box.heights[cell.row] ?? 0) * 100) : ""),
          (typed, row) => run({ type: "SetRowHeight", value: { row: Number(row), share: widthOf(typed) } }),
          { of: () => String(cell?.row ?? 0) },
        )}
      />
    </label>
    <div class="joins" role="group" aria-label={say("cell.list")}>
      {#each LISTS as { words, change } (words)}
        <button type="button" data-cell-list={change.type} onclick={() => run({ type: "FormatParagraphs", value: change })}>
          {say(words)}
        </button>
      {/each}
    </div>
    <div class="joins">
      {#each JOINS as { action, words }}
        {@const command = cellCommand(action, box, at)}
        <button type="button" data-cell-join={action} disabled={!command} onclick={() => command && run(command)}>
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
  p {
    color: var(--ink-soft);
  }
  .color {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 6px 8px;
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
    font-size: var(--text-small);
  }
  .joins {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
</style>
