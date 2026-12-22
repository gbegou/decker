<!--
  The macros panel: the macros found (yours and the ones beside the document), a Run
  button for each, what the running or last macro printed, how it ended, and which
  Python runs them.

  The lists come from the host (see macros.svelte.ts); nothing is decided here.
-->
<script lang="ts">
  import type { Macros } from "../../macros/macros.svelte";
  import { failureTitle } from "../../macros/macros";
  import { say } from "../../words/words";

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

<section class="macros" aria-label={say("toggleMacros")}>
  <h2>{say("menu.macros")}</h2>
  {#if macros.problem}<p class="problem" role="alert">{macros.problem}</p>{/if}
  {#if macros.list && macros.list.macros.length === 0}
    <p class="soft">{say("macros.none")}</p>
  {/if}
  <ul class="list">
    {#each macros.list?.macros ?? [] as macro (macro.path)}
      <li data-macro={macro.file}>
        <div class="text">
          <strong>{macro.name}</strong>
          <span class="scope">{macro.scope === "Person" ? say("macros.person") : say("macros.document")}</span>
          {#if macro.description}<div class="soft">{macro.description}</div>{/if}
        </div>
        <button type="button" disabled={macros.busy} onclick={() => void macros.run(macro.path)}>{say("macros.run")}</button>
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
        <pre class="trace">{macros.end.message}</pre>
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
    {#if macros.interpreter.problem}<p class="problem" role="alert">{macros.interpreter.problem}</p>{/if}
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
    <button type="button" onclick={() => (macros.making = true)}>{say("newMacro")}</button>
  </div>
</section>

<style>
  .macros {
    height: 100%;
    overflow: auto;
    padding: 8px 12px;
    box-sizing: border-box;
  }
  h2,
  h3 {
    margin: 8px 0 4px;
    font-size: 13px;
    font-weight: 600;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    padding: 4px 0;
    border-bottom: 1px solid var(--line);
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  .scope {
    margin-left: 6px;
    padding: 0 6px;
    border-radius: 8px;
    background: var(--accent-soft);
    font-size: 11px;
  }
  .soft {
    color: var(--ink-soft);
    margin: 2px 0;
  }
  .problem {
    color: #b3261e;
    margin: 4px 0;
  }
  .end {
    margin: 8px 0;
    padding: 6px 8px;
    border-radius: var(--radius);
    background: var(--accent-soft);
  }
  .end.bad {
    border: 1px solid #b3261e;
  }
  .trace,
  .printed {
    margin: 4px 0;
    padding: 6px;
    max-height: 220px;
    overflow: auto;
    background: var(--paper);
    color: #1d2230;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    font-size: 12px;
    white-space: pre-wrap;
  }
  .printed span {
    display: block;
  }
  .printed .error {
    color: #b3261e;
  }
  .python {
    display: flex;
    gap: 6px;
  }
  .python input {
    flex: 1;
    min-width: 0;
    height: 26px;
    padding: 0 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: #1d2230;
    font: inherit;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }
  button {
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
    padding: 3px 10px;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.4;
    cursor: default;
  }
</style>
