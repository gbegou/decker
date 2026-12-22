<!--
  "Something is wrong?" and what to do then, as a row of buttons: for the windows that have no
  Help menu (the start screens, decker Talk's page of keys, the managers in windows of their own).
-->
<script lang="ts">
  import type { CommandId } from "../../commands/registry";
  import { diagnosisCommands } from "../../diagnosis/commands";
  import { say } from "../../words/words";
  import type { Words } from "../../words/en";

  /** Those of the commands a row has room for. */
  const shown: CommandId[] = ["copyDiagnostics", "saveDiagnostics", "recordProblem", "debugMode"];
  const commands = diagnosisCommands().filter((command) => shown.includes(command.id));
</script>

<div class="row" role="group" aria-label={say("diagnosis.wrong")} data-diagnosis="row">
  <span>{say("diagnosis.wrong")}</span>
  {#each commands as command (command.id)}
    <button type="button" title={say(`${command.id}.help` as keyof Words)} aria-pressed={command.active?.()} onclick={command.run}>
      {say(command.id)}
    </button>
  {/each}
</div>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 12px;
    font-size: 12px;
    color: var(--ink-soft);
  }
  button {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-decoration: underline dotted;
    cursor: pointer;
  }
  button:hover,
  button[aria-pressed="true"] {
    color: var(--accent);
  }
</style>
