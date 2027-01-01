<!--
  The macros panel: what the running macro asks, what it or the last one printed, how it
  ended; the macros found (yours, the ones beside the document, the extensions, each with its
  switch) with a Run button for each; and which Python runs them.

  The lists come from the host (see macros.svelte.ts); nothing is decided here.
-->
<script lang="ts">
  import type { Macros } from "../../macros/macros.svelte";
  import { inLanguage } from "../../macros/extensions";
  import { failureTitle } from "../../macros/macros";
  import { pythonInUse } from "../../macros/pythons.svelte";
  import type { MacroEntry } from "../../wire/MacroEntry";
  import { say, told } from "../../words/words";
  import MacroQuestion from "./MacroQuestion.svelte";

  interface Props {
    macros: Macros;
  }
  let { macros }: Props = $props();

  /** The Python in use, once it is known. */
  const used = $derived(macros.pythons.used);

  // The panel asks the host for the list, and for the Python that runs them, when it opens.
  $effect(() => {
    void macros.refresh().then(() => macros.pythons.need());
  });

  /** What the last failure says besides its title. */
  const more = $derived(macros.end ? told(macros.end.message).split("\n").slice(1).join("\n").trim() : "");
  /** What was printed, without the error that is said above already: Python ends its own account with it. */
  const printed = $derived.by(() => {
    const { end, output } = macros;
    const last = output.findLastIndex((line) => line.error && line.text.trim() !== "");
    const isSaid = end !== null && end.outcome !== "Done" && output[last]?.text === end.message;
    return isSaid ? output.toSpliced(last, 1) : output;
  });

  /** The sentence that says how the last run ended. */
  const ending = $derived.by(() => {
    const end = macros.end;
    if (!end) return null;
    if (end.outcome === "Done") return say(end.changed ? "macros.done" : "macros.doneOnly");
    if (end.outcome === "Stopped") return say("macros.stopped");
    return end.outcome === "Aborted" ? say("macros.aborted") : say("macros.failed");
  });
</script>

{#snippet listed(macro: MacroEntry)}
  <li data-macro={macro.file}>
    <div class="text">
      <strong>{inLanguage(macro).name}</strong>
      {#if macro.scope !== "Extension"}<span class="badge">{macro.scope === "Person" ? say("macros.person") : say("macros.document")}</span>{/if}
      {#if macro.description}<div class="soft">{inLanguage(macro).description}</div>{/if}
      {#if macro.is_outdated}<div class="soft">{say("macros.outdated")}</div>{/if}
      {#if macro.scope === "Extension"}
        <button type="button" class="quiet" data-macro-copy onclick={() => void macros.copy(macro.path)}>{say("macros.copy")}</button>
      {/if}
    </div>
    <button type="button" disabled={macros.busy || macros.held} onclick={() => void macros.run(macro.path)}>{say("macros.run")}</button>
  </li>
{/snippet}

<section class="pane macros" aria-label={say("toggleMacros")}>
  <h2 class="pane-title">{say("menu.macros")}</h2>
  {#if macros.problem}<p class="problem" role="alert">{told(macros.problem)}</p>{/if}
  {#if macros.asking}
    {#key macros.asking}<MacroQuestion {macros} form={macros.asking} />{/key}
  {/if}
  {#if macros.running}
    <p class="soft" role="status">{say("macros.running", { name: macros.running })}</p>
  {/if}
  {#if ending && macros.end}
    <div class="end" class:bad={macros.end.outcome !== "Done"} data-outcome={macros.end.outcome} role="status">
      <strong>{ending}</strong>
      {#if macros.end.outcome !== "Done" && macros.end.message}
        <div class="title">{failureTitle(macros.end)}</div>
        {#if more}<pre class="trace">{more}</pre>{/if}
      {/if}
    </div>
  {/if}
  {#if printed.length > 0}
    <h3>{say("macros.output")}</h3>
    <pre class="printed" aria-label={say("macros.output")}>{#each printed as line}<span class:error={line.error}>{line.text}</span>{/each}</pre>
  {/if}
  {#if macros.list && macros.list.macros.length === 0 && !macros.running}
    <p class="soft">{say("macros.none")}</p>
  {/if}
  <ul class="list">
    {#each macros.list?.macros ?? [] as macro (macro.path)}{@render listed(macro)}{/each}
  </ul>
  {#if macros.list?.extensions.length}
    <h3>{say("extensions.title")}</h3>
    {#each macros.list.extensions as extension (extension.folder)}
      {@const { name, description } = inLanguage(extension)}
      <div class="extension" data-extension={extension.id}>
        <details>
          <summary class:off={!extension.is_on || extension.problem !== null}>{name}</summary>
          {#if description}<p class="soft">{description}</p>{/if}
          <p class="soft">
            {[
              extension.version && say("extensions.version", { version: extension.version }),
              { Decker: say("extensions.ours"), Person: say("macros.person"), Document: say("macros.document") }[extension.scope],
              extension.scope === "Decker" ? "" : extension.author,
              extension.scope === "Decker" ? "" : extension.license,
            ].filter(Boolean).join(" · ")}
          </p>
          {#if extension.is_on}
            <ul class="list">
              {#each extension.macros as macro (macro.path)}{@render listed(macro)}{/each}
            </ul>
          {/if}
        </details>
        {#if extension.problem === null}
          <label><input type="checkbox" checked={extension.is_on} disabled={macros.busy} onchange={(event) => void macros.setExtension(extension.id, event.currentTarget.checked)} /> {say("extensions.on")}</label>
        {:else}
          <p class="problem">{told(extension.problem)}</p>
        {/if}
      </div>
    {/each}
  {/if}

  <h3>{say("macros.python")}</h3>
  {#if used}
    <p data-python-used>{pythonInUse(used)} <span class="soft">({used.chosen ? say("macros.pythonChosen") : say("macros.pythonAuto")})</span></p>
    {#if used.path}<p class="soft">{used.path}</p>{/if}
    {#if used.problem}<p class="problem" role="alert">{told(used.problem)}</p>{/if}
    {#if used.problem && macros.pythons.progress === null && macros.pythons.getting}
      <p class="soft">{say("python.about")}</p>
      {#if macros.pythons.problem}<p class="problem" role="alert">{told(macros.pythons.problem)}</p>{/if}
      <div class="row"><button type="button" class="main" data-python-get onclick={() => void macros.pythons.getFromNotice()}>{macros.pythons.getting}</button></div>
    {/if}
  {/if}
  <div class="row">
    <button type="button" onclick={() => macros.pythons.show()}>{say("macroInterpreter")}</button>
    <button type="button" onclick={() => void macros.openFolder("Person")}>{say("openMacroFolder")}</button>
    <button type="button" disabled={macros.busy} onclick={() => macros.startMaking()}>{say("newMacro")}</button>
  </div>
</section>

<style>
  .macros {
    padding-bottom: 12px;
    overflow: auto;
  }
  .macros > :global(*) {
    /* The panel scrolls as a whole: what a macro printed is not squeezed to a line by the list under it. */
    flex-shrink: 0;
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
  .extension {
    position: relative;
    border-bottom: 1px solid var(--line);
  }
  /* The switch, at the end of the line of the name. */
  .extension label {
    position: absolute;
    top: 8px;
    right: 0;
    display: flex;
    gap: 4px;
    align-items: center;
  }
  .extension summary {
    padding-right: 72px;
  }
  .off {
    color: var(--ink-soft);
  }
  summary {
    padding: 8px 0;
    font-weight: 600;
    cursor: pointer;
  }
  details .list,
  .extension p {
    margin-inline: 0;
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
    max-height: 320px;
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
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }
</style>
