// The commands of the Help menu for when something goes wrong, the same in every app.

import type { Command, CommandId } from "../commands/registry";
import { diagnosis } from "./diagnosis.svelte";

/** The entries of the Help menu, after the help itself. */
export const DIAGNOSIS_ITEMS: (CommandId | "|")[] = [
  "copyDiagnostics", "saveDiagnostics", "recordProblem", "|", "debugMode", "debugPanel", "openInspector",
];

/** The commands, for the registry of an app. They work wherever the keyboard is. */
export function diagnosisCommands(): Command[] {
  const debug = () => diagnosis()?.state.debug ?? false;
  return [
    { id: "copyDiagnostics", run: () => void diagnosis()?.copy(), everywhere: true },
    { id: "saveDiagnostics", run: () => void diagnosis()?.save(), everywhere: true },
    { id: "recordProblem", run: () => void diagnosis()?.record(), active: () => diagnosis()?.state.recording ?? false, everywhere: true },
    { id: "debugMode", run: () => void diagnosis()?.setDebug(!debug()), active: debug, everywhere: true },
    {
      id: "debugPanel",
      // The key is heard by `DiagnosisLayer`, in every window, also where no registry is.
      shortcut: "F8",
      run: () => {
        const shown = diagnosis();
        if (shown) shown.overlay = !shown.overlay;
      },
      enabled: debug,
      active: () => diagnosis()?.overlay ?? false,
      everywhere: true,
    },
    { id: "openInspector", run: () => void diagnosis()?.inspect(), enabled: debug, everywhere: true },
  ];
}
