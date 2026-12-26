// The table of the numbers of a chart, as the browser tests of decker Stage and decker Write use it
// (parts/slides/ChartTable.svelte).

/** The field of a cell; -1 is the row of the names of the series, and the column of those of the rows. */
export const cell = (page, row, column) => page.locator(`[data-chart-cell="${row},${column}"]`);

/** What the table shows: the names of the series, then the rows. */
export const shown = (page) =>
  page.locator("[data-chart] tr").evaluateAll((rows) => rows.map((row) => [...row.querySelectorAll("input")].map((one) => one.value)));

/** Pastes a text in the field that has the keyboard, as a spreadsheet copies its cells. */
export const paste = (page, text) =>
  page.evaluate((copied) => {
    const clipboardData = new DataTransfer();
    clipboardData.setData("text/plain", copied);
    document.activeElement.dispatchEvent(new ClipboardEvent("paste", { clipboardData, bubbles: true, cancelable: true }));
  }, text);
