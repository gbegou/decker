<!--
  The numbers of a chart, in a table as a spreadsheet has them: a row for each category, a
  column for each series. It is read from the Typst source of the chart and written back in
  it (slides/chartSource.ts); each change is one change of the source, and one step to undo.

  Keys, as in a spreadsheet: Tab goes along the row, then on to the buttons; Enter goes down,
  to the column where the row was begun; the arrows go from cell to cell. Escape gives back what
  was in the cell. Cells copied from a spreadsheet are pasted from the cell on.
-->
<script lang="ts">
  import { keptFields } from "../../document/kept.svelte";
  import { tick, untrack } from "svelte";
  import { GREY, hexOf } from "../../document/fields";
  import {
    columns, fewestRows, nextInk, takes, takesSeries, width, withInk, withoutRow, withoutSeries, withRow, withRowName, withSeries,
    withSeriesName, withValue,
  } from "../../slides/chart";
  import { cellsOf, isTable, keepsShares, numberIn, pasted, type Place } from "../../slides/chartPaste";
  import { type Chart, type Ink, readChart, type Value, writeChart } from "../../slides/chartSource";
  import { providedColors, shownColor } from "../../slides/colors";
  import type { Paint } from "../../wire/Paint";
  import { say } from "../../words/words";
  import ColorField from "../ColorField.svelte";

  interface Props {
    /** The Typst source of the element. */
    source: string;
    /** Called with the source after each change. */
    onchange: (source: string) => void;
    /** What Ctrl+Z and Ctrl+Y do in a cell where nothing is being typed. */
    onundo: () => void;
    onredo: () => void;
  }
  let { source, onchange, onundo, onredo }: Props = $props();
  const kept = keptFields();

  /** The sources sent and not come back yet: a change made meanwhile is made to the last of them. */
  let sent: string[] = $state([]);
  $effect(() => {
    const come = source;
    // Those before the one come back are answered too. Another source, of an undo or of someone
    // else, takes the place of all.
    untrack(() => (sent = sent.includes(come) ? sent.slice(sent.lastIndexOf(come) + 1) : []));
  });
  const chart = $derived(readChart(sent.at(-1) ?? source));

  const themed = providedColors();
  /** The cell the keyboard was in last: what the buttons and the color are about. */
  let at: Place = $state({ row: 0, column: 0 });
  /** The column where the row being typed was begun. */
  let begun = 0;
  /** Whether the keyboard comes to a cell by Tab. */
  let tabbed = false;
  /** The most letters a cell shows; and one that names a row, which stays in sight beside the others. */
  const [WIDEST, WIDEST_NAME] = [24, 18];
  /** What to say of the last thing typed or pasted. */
  let told = $state("");
  let table: HTMLTableElement | undefined = $state();

  /** The least column: that of the names of the rows, which points do not have. */
  const least = $derived(chart?.shape === "points" ? 0 : -1);
  const row = $derived(chart ? Math.min(at.row, chart.rows.length - 1) : 0);
  const column = $derived(chart ? Math.min(at.column, columns(chart) - 1) : 0);
  /** The series of the cell, from 0. */
  const series = $derived(chart ? Math.max(0, Math.floor(column / width(chart))) : 0);
  /** The rank of the color shown: that of the slice, or of the series. */
  const rank = $derived(chart?.shape === "slices" ? Math.max(0, row) : series);

  /** Sends the source of a chart changed. */
  function change(next: Chart): void {
    const written = writeChart(next);
    if (!chart || written === writeChart(chart)) return;
    sent = [...sent, written];
    onchange(written);
  }

  /** A color for a new series. */
  const ink = (used: Ink[]): Ink => nextInk(used, themed());
  /** A color as the panel can show it: one written some other way is gray. */
  const paint = (color: Ink | undefined): Paint => (color === undefined || (typeof color === "object" && "markup" in color) ? GREY : color);
  /** The same, for a style sheet. */
  const css = (color: Ink | undefined): string => hexOf(shownColor(paint(color), themed()));

  /** How a value is shown in its cell. */
  const shown = (value: Value): string => (value === null ? "" : String(value));
  /** What a series is called, for those who hear the table. */
  const called = (of: Chart, rank: number): string => of.series[rank] || say("chart.unnamed", { number: rank + 1 });

  /** What the cell at a place is called. */
  function named(of: Chart, place: Place): string {
    const its = of.rows[place.row]?.name || String(place.row + 1);
    if (of.shape === "slices") return say("chart.slice", { row: its });
    const of_series = called(of, Math.floor(place.column / width(of)));
    if (of.shape === "points") return say(place.column % 2 === 0 ? "chart.pointX" : "chart.pointY", { series: of_series, row: its });
    return say("chart.cell", { series: of_series, row: its });
  }

  /** How wide a cell is for what it holds: letters are narrower than the digits a `ch` is made for. */
  const widthFor = (value: string, column: number): string =>
    column < 0 ? `calc(${(Math.min(value.length, WIDEST_NAME) + 1) * 0.85}ch + 12px)` : `calc(${Math.min(value.length, WIDEST) + 1}ch + 12px)`;
  /** What the tooltip of a cell says: all of it, where some may be cut. */
  const whole = (value: string, column: number): string | undefined => (value.length > (column < 0 ? WIDEST_NAME / 2 : WIDEST) ? value : undefined);
  /** The width of the names of the rows, under which a cell the keyboard comes to must not end. */
  let names = $state(0);

  /** The field of a cell, if there is one. */
  const field = (place: Place): HTMLInputElement | null =>
    table?.querySelector<HTMLInputElement>(`[data-chart-cell="${place.row},${place.column}"]`) ?? null;

  /** Gives the keyboard to a cell, once it is there; `along`: the row being typed is still the one begun. */
  async function go(place: Place, along = false): Promise<void> {
    await tick();
    tabbed = along;
    const cell = field(place);
    cell?.focus();
    cell?.select();
  }

  /** The keyboard has come to a cell. */
  function came(place: Place): void {
    if (!tabbed) begun = place.column;
    tabbed = false;
    at = place;
  }

  /** Whether the caret of a field is where an arrow leaves it. */
  function atEnd(cell: HTMLInputElement, left: boolean): boolean {
    const [from, to] = [cell.selectionStart ?? 0, cell.selectionEnd ?? 0];
    if (from === 0 && to === cell.value.length) return true;
    return from === to && from === (left ? 0 : cell.value.length);
  }

  /** The place an arrow or Enter goes to from a cell; `null` for a key that stays in it. */
  function towards(event: KeyboardEvent, place: Place): Place | null {
    const cell = event.currentTarget as HTMLInputElement;
    const across = place.row < 0 && chart ? width(chart) : 1;
    switch (event.key) {
      case "Enter":
        return event.shiftKey ? { ...place, row: place.row - 1 } : { row: place.row + 1, column: begun };
      case "ArrowDown":
        return { ...place, row: place.row + 1 };
      case "ArrowUp":
        // The name of a series of points is over its two columns.
        return { row: place.row - 1, column: place.row === 0 && chart?.shape === "points" ? place.column - (place.column % 2) : place.column };
      case "ArrowLeft":
        return atEnd(cell, true) ? { ...place, column: place.column - across } : null;
      case "ArrowRight":
        return atEnd(cell, false) ? { ...place, column: place.column + across } : null;
      default:
        return null;
    }
  }

  /** The keys of a cell. */
  function keyed(event: KeyboardEvent, place: Place, value: string): void {
    const cell = event.currentTarget as HTMLInputElement;
    tabbed = event.key === "Tab";
    if (event.isComposing) return;
    const settled = cell.value === value;
    const key = event.key.toLowerCase();
    if ((event.ctrlKey || event.metaKey) && !event.altKey && settled && (key === "z" || key === "y")) {
      event.preventDefault();
      event.stopPropagation();
      sent = [];
      if (key === "y" || event.shiftKey) onredo();
      else onundo();
      return;
    }
    if (event.key === "Escape" && !settled) {
      event.stopPropagation();
      cell.value = value;
      // What was typed is given up: nothing is left to send.
      cell.dispatchEvent(new Event("input", { bubbles: true }));
      cell.select();
      return;
    }
    if (event.ctrlKey || event.metaKey || event.altKey || (event.shiftKey && event.key !== "Enter")) return;
    const to = towards(event, place);
    if (!to) return;
    event.preventDefault();
    if (field(to)) void go(to, event.key === "Enter");
    // At the edge of the table, what was typed is taken all the same.
    else if (event.key === "Enter") cell.dispatchEvent(new Event("change"));
  }

  /** A value typed. What is not a number is not taken, and the cell says so. */
  function typed(cell: HTMLInputElement, place: Place): void {
    if (!chart) return;
    const old = chart.rows[place.row]?.values[place.column] ?? null;
    const value = numberIn(cell.value, { shares: keepsShares(chart) });
    const taken = value !== undefined && takes(chart, value);
    told = taken ? "" : say(chart.filled ? "chart.notPositive" : "chart.notNumber", { typed: cell.value });
    if (taken) change(withValue(chart, place.row, place.column, value));
    else cell.value = shown(old);
    // The same number written otherwise (1.50) changes nothing: it is shown as the others.
    void tick().then(() => (cell.value = shown(chart?.rows[place.row]?.values[place.column] ?? null)));
  }

  /** Cells pasted from a spreadsheet; the text of one cell is left to the field. */
  function paste(event: ClipboardEvent, place: Place): void {
    const text = event.clipboardData?.getData("text/plain") ?? "";
    if (!chart || !isTable(text)) return;
    event.preventDefault();
    const cell = event.currentTarget as HTMLInputElement;
    const done = pasted(chart, place, cellsOf(text), ink);
    told = done.skipped > 0 ? say("chart.skipped", { count: done.skipped }) : "";
    change(done.chart);
    void tick().then(() => (field(place) ?? cell).select());
  }

  /** Adds a row under the one of the cell. */
  function addRow(): void {
    if (!chart) return;
    change(withRow(chart, row, ink));
    void go({ row: row + 1, column: least });
  }

  /** Adds a series after the one of the cell. */
  function addSeries(): void {
    if (!chart) return;
    change(withSeries(chart, series, ink));
    void go({ row: -1, column: (series + 1) * width(chart) });
  }
</script>

{#snippet cell(place: Place, value: string, label: string, take: (cell: HTMLInputElement) => void)}
  <input
    type="text"
    class:number={place.row >= 0 && place.column >= 0}
    inputmode={place.row >= 0 && place.column >= 0 ? "decimal" : "text"}
    autocomplete="off"
    spellcheck="false"
    data-chart-cell="{place.row},{place.column}"
    aria-label={label}
    data-tip={whole(value, place.column)}
    style:width="max(100%, {widthFor(value, place.column)})"
    style:min-width="max({place.column < 0 ? 92 : 60}px, {widthFor(value, place.column)})"
    tabindex={place.row === row ? 0 : -1}
    onfocus={() => came(place)}
    onkeydown={(event) => keyed(event, place, value)}
    onpaste={(event) => paste(event, place)}
    {@attach kept(() => value, (_, __, field) => {
      take(field as HTMLInputElement);
      return false;
    })}
  />
{/snippet}

{#if chart}
  {@const of = chart}
  <section aria-label={say("chart.title")} data-chart={of.shape}>
    <h3>{say("chart.title")}</h3>
    <div class="scroll" style:scroll-padding-left="{names}px">
      <table bind:this={table} onpointerdown={() => (tabbed = false)}>
        <thead>
          {#if of.shape !== "slices"}
            <tr>
              <td bind:offsetWidth={names}></td>
              {#each of.series as name, rank}
                <th scope="col" colspan={width(of)} style:border-bottom-color={css(of.colors[rank])}>
                  {@render cell({ row: -1, column: rank * width(of) }, name, say("chart.seriesName", { number: rank + 1 }), (field) =>
                    change(withSeriesName(of, rank, field.value.trim())))}
                </th>
              {/each}
            </tr>
          {/if}
          {#if of.shape === "points"}
            <tr class="axes">
              <td></td>
              {#each of.series as _}<th scope="col">{say("chart.x")}</th><th scope="col">{say("chart.y")}</th>{/each}
            </tr>
          {/if}
        </thead>
        <tbody>
          {#each of.rows as line, row}
            <tr>
              {#if of.shape === "points"}
                <th scope="row" class="rank">{row + 1}</th>
              {:else}
                <th scope="row" class="name" style:border-left-color={of.shape === "slices" ? css(of.colors[row]) : "transparent"}>
                  {@render cell({ row, column: -1 }, line.name, say("chart.rowName", { number: row + 1 }), (field) =>
                    change(withRowName(of, row, field.value.trim())))}
                </th>
              {/if}
              {#each line.values as value, column}
                <td>{@render cell({ row, column }, shown(value), named(of, { row, column }), (field) => typed(field, { row, column }))}</td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <p role="status" class="told">{told}</p>
    <div class="buttons">
      <button type="button" data-chart-add-row onclick={addRow}>{say("chart.addRow")}</button>
      <button
        type="button"
        data-chart-remove-row
        disabled={of.rows.length <= fewestRows(of) || row < 0}
        onclick={() => change(withoutRow(of, row))}
      >
        {say("chart.removeRow")}
      </button>
      {#if takesSeries(of)}
        <button type="button" data-chart-add-series onclick={addSeries}>{say("chart.addSeries")}</button>
        <button type="button" data-chart-remove-series disabled={of.series.length < 2} onclick={() => change(withoutSeries(of, series))}>
          {say("chart.removeSeries")}
        </button>
      {/if}
    </div>
    <div class="color" data-chart-color>
      <span>{of.shape === "slices" ? say("chart.sliceColor") : say("chart.seriesColor")}</span>
      <ColorField
        value={paint(of.colors[rank])}
        label={of.shape === "slices"
          ? say("chart.colorOf", { name: of.rows[rank]?.name || String(rank + 1) })
          : say("chart.colorOf", { name: called(of, rank) })}
        onchange={(chosen) => change(withInk(of, rank, chosen))}
      />
    </div>
    <p>{say("chart.pasteHint")}</p>
  </section>
{/if}

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .scroll {
    max-height: 300px;
    overflow: auto;
    border: 1px solid var(--line);
    border-radius: var(--radius-small);
    background: var(--field);
  }
  table {
    border-collapse: separate;
    border-spacing: 0;
  }
  td,
  th {
    padding: 0;
    border-right: 1px solid var(--line);
    border-bottom: 1px solid var(--line);
    font-weight: normal;
  }
  thead {
    position: sticky;
    top: 0;
    z-index: 1;
    background: var(--panel);
  }
  /* The color of the series, under its name. */
  thead th[colspan] {
    border-bottom: 3px solid var(--line);
  }
  .axes th,
  .rank {
    padding: 2px 6px;
    color: var(--ink-soft);
    font-size: var(--text-small);
    text-align: right;
  }
  /* The names of the rows stay while the numbers go along under them. */
  tbody th,
  td:first-child:empty {
    position: sticky;
    left: 0;
    background: var(--field);
  }
  td:first-child:empty {
    z-index: 1;
    background: var(--panel);
  }
  .name {
    border-left: 3px solid transparent;
  }
  input {
    height: var(--control-small);
    padding: 0 6px;
    border: 0;
    border-radius: 0;
    background: transparent;
  }
  input.number {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  input:focus {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .buttons {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
  .color {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px 8px;
    min-height: 26px;
  }
  .color span,
  p {
    margin: 0;
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .told:empty {
    display: none;
  }
</style>
