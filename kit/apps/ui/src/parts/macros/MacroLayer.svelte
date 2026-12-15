<!--
  What a window shows about macros outside the panel: the bar "macro running" with its
  Stop button, the question asked once before a macro that came with the document runs,
  and the box that makes a new macro.

  A window puts this once, whether or not the panel is open.
-->
<script lang="ts">
  import type { Macros } from "../../macros/macros.svelte";
  import { macroFileName } from "../../macros/macros";
  import type { MacroScope } from "../../wire/MacroScope";
  import { say } from "../../words/words";

  interface Props {
    macros: Macros;
  }
  let { macros }: Props = $props();

  let name = $state("");
  let scope = $state<MacroScope>("Person");
  /** The example to start from, empty for the commented starter. */
  let from = $state("");

  // The window hears the pushes about macros for as long as it is open.
  $effect(() => macros.listen());
  $effect(() => {
    void macros.refresh();
  });

  /** Whether what was typed makes a usable file name. */
  const usable = $derived(macroFileName(name) !== "");

  /** Makes the macro and forgets what was typed. */
  function make(): void {
    if (!usable) return;
    void macros.make(macroFileName(name), scope, from === "" ? null : from);
    name = "";
  }
</script>

{#if macros.running}
  <div class="bar" role="status" data-macro-running>
    {say("macros.running", { name: macros.running })}
    <button type="button" onclick={() => void macros.stop()}>{say("macros.stop")}</button>
  </div>
{/if}

{#if macros.consent}
  <div class="veil" role="presentation">
    <div class="box" role="dialog" aria-label={say("macros.consentTitle")}>
      <h2>{say("macros.consentTitle")}</h2>
      <p>{say("macros.consentLead")}</p>
      <p class="soft">{macros.consent.folder}</p>
      <p class="soft">{say("macros.consentFile")}</p>
      <pre>{macros.consent.text}</pre>
      <div class="row">
        <button type="button" onclick={() => (macros.consent = null)}>{say("macros.cancel")}</button>
        <button type="button" class="go" data-answer="allow" onclick={() => void macros.allow()}>{say("macros.consentAllow")}</button>
      </div>
    </div>
  </div>
{/if}

{#if macros.making}
  <div class="veil" role="presentation">
    <div class="frame" role="dialog" aria-label={say("newMacro")}>
    <form
      class="box"
      onsubmit={(event) => {
        event.preventDefault();
        make();
      }}
    >
      <h2>{say("newMacro")}</h2>
      <label>{say("macros.newName")} <input bind:value={name} /></label>
      <label>
        {say("macros.newScope")}
        <select bind:value={scope}>
          <option value="Person">{say("macros.newPerson")}</option>
          <option value="Document">{say("macros.newDocument")}</option>
        </select>
      </label>
      <label>
        {say("macros.examples")}
        <select bind:value={from}>
          <option value="">{say("macros.starter")}</option>
          {#each macros.list?.examples ?? [] as example}
            <option value={example.id}>{example.name}</option>
          {/each}
        </select>
      </label>
      <div class="row">
        <button type="button" onclick={() => (macros.making = false)}>{say("macros.cancel")}</button>
        <button type="submit" class="go" disabled={!usable}>{say("macros.make")}</button>
      </div>
    </form>
    </div>
  </div>
{/if}

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 12px;
    background: var(--accent-soft);
    border-bottom: 1px solid var(--line);
  }
  .veil {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 25%);
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding-top: 12vh;
    z-index: 20;
  }
  .box {
    width: 460px;
    max-width: calc(100vw - 32px);
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 16px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 8px;
    box-shadow: 0 12px 40px rgb(0 0 0 / 25%);
  }
  h2 {
    margin: 0;
    font-size: 14px;
  }
  p {
    margin: 0;
  }
  .soft {
    color: var(--ink-soft);
    word-break: break-all;
  }
  pre {
    margin: 0;
    max-height: 240px;
    overflow: auto;
    padding: 6px;
    background: var(--paper);
    color: #1d2230;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    font-size: 12px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  input,
  select {
    height: 28px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: #1d2230;
    font: inherit;
    padding: 0 6px;
  }
  .row {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  button {
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
    padding: 4px 12px;
    cursor: pointer;
  }
  button.go {
    border: 0;
    background: var(--accent);
    color: white;
  }
  button:disabled {
    opacity: 0.4;
  }
</style>
