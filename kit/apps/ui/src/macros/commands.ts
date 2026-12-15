// The commands of the Macros menu, the same in decker Write and decker Stage.
//
// Each app adds these to its own registry; they only need the `Macros` of the window.

import type { Command } from "../commands/registry";
import type { Macros } from "./macros.svelte";

/** The commands about macros, for a window that has `macros`. */
export function macroCommands(macros: Macros): Command[] {
  return [
    { id: "toggleMacros", run: () => (macros.panel = !macros.panel), active: () => macros.panel },
    {
      id: "newMacro",
      run: () => {
        macros.panel = true;
        macros.making = true;
      },
      enabled: () => !macros.busy,
    },
    { id: "openMacroFolder", run: () => void macros.openFolder("Person") },
    { id: "stopMacro", run: () => void macros.stop(), enabled: () => macros.busy },
    { id: "macroInterpreter", run: () => (macros.panel = true) },
  ];
}
