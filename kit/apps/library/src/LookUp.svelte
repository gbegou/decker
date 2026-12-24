<!--
  Looking up a DOI or an arXiv id: the one thing decker asks of the network. The first time, the
  person is told exactly what is sent and to whom, and says whether it may be.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import { libraryOptions, type OpenLibrary } from "$ui/library/open.svelte";
  import type { BibEntryEdit } from "$ui/wire/BibEntryEdit";
  import { say } from "$ui/words/words";
  import type { LibraryBackend } from "./backend";
  import type { Tools } from "./tools";

  interface Props {
    backend: LibraryBackend;
    library: OpenLibrary;
    tools: Tools;
    /** What to look up at once; empty to have it typed. */
    text: string;
    onfound: (record: BibEntryEdit) => void;
    oncancel: () => void;
  }
  let { backend, library, tools, text, onfound, oncancel }: Props = $props();

  // The field starts with what was asked, and is then the person's to type in.
  // svelte-ignore state_referenced_locally
  let typed = $state(text);
  let step: "typing" | "asking" | "looking" = $state("typing");
  let failed = $state("");

  async function look(): Promise<void> {
    step = "looking";
    failed = "";
    try {
      const record = await library.lookUp(typed);
      if (record) onfound(record);
      else step = "asking";
    } catch (error) {
      failed = error instanceof Error ? error.message : String(error);
      step = "typing";
    }
  }

  async function allow(): Promise<void> {
    tools.chose(await libraryOptions(backend, { type: "AllowLookUp", value: { allowed: true } }));
    await look();
  }

  let field: HTMLInputElement | undefined = $state();
  onMount(() => {
    if (text.trim() === "") field?.focus();
    else void look();
  });
</script>

<form class="look" aria-label={say("manager.lookUp")} onsubmit={(event) => (event.preventDefault(), void look())}>
  <label>
    <span>{say("manager.identifier")}</span>
    <input bind:this={field} bind:value={typed} disabled={step !== "typing"} spellcheck="false" placeholder="10.1234/example" />
  </label>
  {#if step === "asking"}
    <div class="ask" role="alert">
      <h3>{say("manager.askAllow")}</h3>
      <p>{say("manager.askAllowMore")}</p>
      <div class="actions start">
        <button type="button" class="main" onclick={() => void allow()}>{say("manager.allow")}</button>
        <button type="button" onclick={oncancel}>{say("manager.cancel")}</button>
      </div>
    </div>
  {:else}
    {#if failed}<p class="failed" role="alert">{failed}</p>{/if}
    <div class="actions start">
      {#if step === "looking"}<span class="hint" role="status">{say("manager.looking")}</span>{/if}
      <button type="submit" class="main" disabled={step === "looking" || typed.trim() === ""}>{say("manager.find")}</button>
      <button type="button" onclick={oncancel}>{say("manager.cancel")}</button>
    </div>
  {/if}
</form>

<style>
  .look,
  label,
  .ask {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .look {
    gap: var(--space-5);
  }
  label span {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .ask {
    padding: var(--space-5);
    border-radius: var(--radius);
    background: var(--warning-soft);
  }
  .failed {
    color: var(--error);
  }
</style>
