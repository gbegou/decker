// The commands of decker Stage's Table menu, for the cell of a table the caret is in: rows
// and columns, cells merged and split. The panel of the table has the cell's colour and its
// column's width (CellPanel.svelte).

import type { Command } from "$ui/commands/registry";
import { cellCommand, cellOf, type CellAction } from "$ui/slides/tables";
import type { OpenPresentation } from "$ui/slides/open.svelte";
import { editedElement } from "$ui/slides/selection";
import type { SlideCommand } from "$ui/wire/SlideCommand";

/** The commands of the Table menu, in its order; `|` draws a line. */
export const TABLE_MENU = [
  "rowAbove", "rowBelow", "columnLeft", "columnRight", "|", "removeRow", "removeColumn", "|", "mergeRight", "mergeDown", "splitCell",
] as const;

/** The commands of the Table menu. */
export function tableCommands(presentation: OpenPresentation): Command[] {
  /** What an action does where the caret is; `null` when it cannot be done there. */
  const at = (action: CellAction): SlideCommand | null => {
    const cell = cellOf(presentation.selection);
    const edited = editedElement(presentation.selection);
    const kind = edited === null ? undefined : presentation.element(edited)?.kind;
    return cell && kind?.type === "Table" ? cellCommand(action, kind.value, cell) : null;
  };
  return TABLE_MENU.filter((id) => id !== "|").map((id) => ({
    id,
    enabled: () => at(id) !== null,
    run: () => {
      const command = at(id);
      if (command) presentation.run(command);
    },
  }));
}
