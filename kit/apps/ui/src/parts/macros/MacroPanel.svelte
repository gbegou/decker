<!--
  The macros panel: the macros found (yours and the ones beside the document), a Run
  button for each, what the running or last macro printed, how it ended, and which
  Python runs them.

  The lists come from the host (see macros.svelte.ts); nothing is decided here.
-->
<script lang="ts">
  import type { Macros } from "../../macros/macros.svelte";
  import { failureTitle } from "../../macros/macros";
  import { say, told } from "../../words/words";

  interface Props {
    macros: Macros;
  }
  let { macros }: Props = $props();

  /** The path typed in the field of the interpreter, empty until the person types. */
  let typed = $state("");

  // The panel asks the host for the list, and for the Python that runs them, when it opens.
  $effect(() => {
    void macros.refresh().then(() => macros.findPython());
  });

  /** The sentence that says how the last run ended. */
  const ending = $derived.by(() => {
    const end = macros.end;
    if (!end) return null;
    if (end.outcome === "Done") return say("macros.done");
    if (end.outcome === "Stopped") return say("macros.stopped");
    return end.outcome === "Aborted" ? say("macros.aborted") : say("macros.failed");
  });
</script>

<section class="pane macros" aria-label={say("toggleMacros")}>
  <h2 class="pane-title">{say("menu.macros")}</h2>
  {#if macros.problem}<p class="problem" role="alert">{told(macros.problem)}</p>{/if}
  {#if macros.list && macros.list.macros.length === 0}
    <p class="soft">{say("macros.none")}</p>
  {/if}
  <ul class="list">
    {#each macros.list?.macros ?? [] as macro (macro.path)}
      <li data-macro={macro.file}>
        <div class="text">
          <strong>{macro.name}</strong>
          <span class="badge">{macro.scope === "Person" ? say("macros.person") : say("macros.document")}</span>
          {#if macro.description}<div class="soft">{macro.description}</div>{/if}
        </div>
        <button type="button" disabled={macros.busy || macros.held} onclick={() => void macros.run(macro.path)}>{say("macros.run")}</button>
      </li>
    {/each}
  </ul>

  {#if macros.running}
    <p class="soft" role="status">{say("macros.running", { name: macros.running })}</p>
  {/if}
  {#if ending && macros.end}
    <div class="end" class:bad={macros.end.outcome !== "Done"} data-outcome={macros.end.outcome} role="status">
      <strong>{ending}</strong>
      {#if macros.end.outcome !== "Done" && macros.end.message}
        <div class="title">{failureTitle(macros.end)}</div>
        <pre class="trace">{told(macros.end.message)}</pre>
      {/if}
    </div>
  {/if}
  {#if macros.output.length > 0}
    <h3>{say("macros.output")}</h3>
    <pre class="printed" aria-label={say("macros.output")}>{#each macros.output as line}<span class:error={line.error}>{line.text}</span>{/each}</pre>
  {/if}

  <h3>{say("macros.python")}</h3>
  {#if macros.interpreter}
    <p class="soft">
      {macros.interpreter.path ?? ""}
      {macros.interpreter.version ?? ""}
      ({macros.interpreter.chosen ? say("macros.pythonChosen") : say("macros.pythonAuto")})
    </p>
    {#if macros.interpreter.problem}<p class="problem" role="alert">{told(macros.interpreter.problem)}</p>{/if}
  {/if}
  <form
    class="python"
    onsubmit={(event) => {
      event.preventDefault();
      void macros.choose(typed.trim() === "" ? null : typed.trim());
    }}
  >
    <input bind:value={typed} aria-label={say("macros.pythonChoose")} placeholder={say("macros.pythonChoose")} />
    <button type="submit">{say("macros.pythonSet")}</button>
  </form>
  <div class="row">
    <button type="button" onclick={() => {
        typed = "";
        void macros.choose(null);
      }}>{say("macros.pythonAutomatic")}</button>
    <button type="button" onclick={() => void macros.openFolder("Person")}>{say("openMacroFolder")}</button>
    <button type="button" disabled={macros.busy} onclick={() => macros.startMaking()}>{say("newMacro")}</button>
  </div>
</section>

<style>
  .macros {
    padding-bottom: 12px;
    overflow: auto;
  }
  .macros > :global(:not(h2)) {
    margin-inline: 12px;
  }
  h3 {
    margin-top: 16px;
    margin-bottom: 4px;
  }
  .list {
    margin: 0 12px;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    padding: 8px 0;
    border-bottom: 1px solid var(--line);
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  .badge {
    margin-left: 4px;
  }
  .soft {
    margin-block: 2px;
    color: var(--ink-soft);
    font-size: var(--text-small);
    overflow-wrap: anywhere;
  }
  .problem {
    margin-block: 4px;
    color: var(--error);
  }
  .end {
    margin-block: 10px;
    padding: 8px 10px;
    border-radius: var(--radius);
    background: var(--accent-soft);
  }
  .end.bad {
    background: var(--error-soft);
  }
  .trace,
  .printed {
    margin-block: 4px;
    padding: 8px;
    max-height: 220px;
    overflow: auto;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--field);
    font-family: var(--mono);
    font-size: var(--text-small);
    white-space: pre-wrap;
  }
  .printed span {
    display: block;
  }
  .printed .error {
    color: var(--error);
  }
  .python {
    display: flex;
    gap: 6px;
  }
  .python input {
    flex: 1;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }
</style>
