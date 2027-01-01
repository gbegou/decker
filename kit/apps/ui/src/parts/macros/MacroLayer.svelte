<!--
  What a window shows about macros outside the panel: the bar "macro running" with its
  Stop button, the question asked once before a macro that came with the document runs,
  the box that makes a new macro, the list of Pythons, and what is said when there is none.

  A window puts this once, whether or not the panel is open.
-->
<script lang="ts">
  import type { Macros } from "../../macros/macros.svelte";
  import { macroFileName } from "../../macros/macros";
  import type { MacroScope } from "../../wire/MacroScope";
  import { say, told } from "../../words/words";
  import { dialog } from "../dialog";
  import PythonNotice from "./PythonNotice.svelte";
  import PythonPicker from "./PythonPicker.svelte";
  import PythonQuestion from "./PythonQuestion.svelte";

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
    // The status bar says which Python runs macros, to who has some, and a notice when there is none. Finding it may
    // start one: once the document shows.
    let timer: ReturnType<typeof setTimeout> | undefined;
    void macros.refresh().then(() => {
      if (macros.hasOwn) timer = setTimeout(() => void macros.pythons.need(), 2000);
    });
    return () => clearTimeout(timer);
  });

  /** Whether what was typed makes a usable file name. */
  const usable = $derived(macroFileName(name) !== "");

  /** Makes the macro and forgets what was typed; the name stays when it is refused, to be changed. */
  async function make(): Promise<void> {
    if (usable && (await macros.make(macroFileName(name), scope, from === "" ? null : from))) name = "";
  }
</script>

{#if macros.running}
  <div class="question" role="status" data-macro-running>
    {say("macros.running", { name: macros.running })}
    <button type="button" onclick={() => void macros.stop()}>{say("macros.stop")}</button>
  </div>
{/if}

{#if macros.consent}
  {@const from = macros.consent.extension}
  {@const title = from === null ? say("macros.consentTitle") : say("macros.consentExtension", { name: from })}
  <div class="veil" role="presentation">
    <div class="dialog box" role="dialog" aria-label={title} use:dialog={() => (macros.consent = null)}>
      <h2>{title}</h2>
      <p>{from === null ? say("macros.consentLead") : say("macros.consentExtensionLead")}</p>
      <p class="soft">{macros.consent.folder}</p>
      <p class="soft">{say("macros.consentFile")}</p>
      <pre>{macros.consent.text}</pre>
      {#if macros.consent.others.length > 0}
        <p class="soft">{say("macros.consentOthers", { count: macros.consent.others.length })}</p>
        <div class="others">
          {#each macros.consent.others as { name, text } (name)}
            <details data-consent-file={name}><summary>{name}</summary><pre>{text}</pre></details>
          {/each}
        </div>
      {/if}
      <div class="actions">
        <button type="button" onclick={() => (macros.consent = null)}>{say("macros.cancel")}</button>
        <button type="button" class="main" data-answer="allow" onclick={() => void macros.allow()}>{say("macros.consentAllow")}</button>
      </div>
    </div>
  </div>
{/if}

{#if macros.pythons.notice}<PythonNotice pythons={macros.pythons} />{/if}
{#if macros.pythons.open}
  {#if macros.pythons.asks}<PythonQuestion pythons={macros.pythons} />{:else}<PythonPicker pythons={macros.pythons} />{/if}
{/if}

{#if macros.making}
  <div class="veil" role="presentation">
    <div class="frame" role="dialog" aria-label={say("macros.newTitle")} use:dialog={() => (macros.making = false)}>
    <form
      class="dialog box"
      onsubmit={(event) => {
        event.preventDefault();
        void make();
      }}
    >
      <h2>{say("macros.newTitle")}</h2>
      <label>{say("macros.newName")} <input bind:value={name} /></label>
      {#if macros.problem}<p class="problem" role="alert">{told(macros.problem)}</p>{/if}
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
      <div class="actions">
        <button type="button" onclick={() => (macros.making = false)}>{say("macros.cancel")}</button>
        <button type="submit" class="main" disabled={!usable}>{say("macros.make")}</button>
      </div>
    </form>
    </div>
  </div>
{/if}

<style>
  .box {
    width: 480px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 20px;
  }
  .problem {
    margin: 0;
    color: var(--error);
    overflow-wrap: anywhere;
  }
  .soft {
    color: var(--ink-soft);
    overflow-wrap: anywhere;
  }
  pre {
    margin: 0;
    max-height: 240px;
    overflow: auto;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--field);
    font-family: var(--mono);
    font-size: var(--text-small);
  }
  .others {
    flex-shrink: 0;
    max-height: 30vh;
    overflow: auto;
  }
  summary {
    cursor: pointer;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    color: var(--ink-soft);
  }
</style>
