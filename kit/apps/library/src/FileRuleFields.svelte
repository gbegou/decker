<!-- The part of the options that says where attached files are kept, and under which names. -->
<script lang="ts">
  import type { FileRule } from "$ui/wire/FileRule";
  import type { ManagerOptions } from "$ui/wire/ManagerOptions";
  import { say } from "$ui/words/words";
  import type { LibraryBackend } from "./backend";

  interface Props {
    backend: LibraryBackend;
    options: ManagerOptions;
    /** The choice, changed as the person changes it. */
    rule: FileRule;
  }
  let { backend, options, rule = $bindable() }: Props = $props();

  /** The ready-made pattern that is chosen; empty for one of the person's own. */
  const known = $derived(options.file_patterns.some(([pattern]) => pattern === rule.name.trim()) ? rule.name.trim() : "");

  async function choose(): Promise<void> {
    const folder = await backend.chooseFolder();
    if (folder) rule.folder = folder;
  }
</script>

<section>
  <h3>{say("manager.fileRule")}</h3>
  <label class="check"><input type="checkbox" bind:checked={rule.kept} />{say("manager.fileRule.kept")}</label>
  <p class="hint">{say("manager.fileRule.keptHint")}</p>
  {#if rule.kept}
    <label class="line">{say("manager.fileRule.folder")}
      <span class="row"><input bind:value={rule.folder} spellcheck="false" /><button type="button" onclick={() => void choose()}>{say("manager.fileRule.choose")}</button></span>
    </label>
    <p class="hint">{say("manager.fileRule.folderHint")}</p>
    <label class="line">{say("manager.fileRule.names")}
      <select value={known} onchange={(event) => (rule.name = event.currentTarget.value || rule.name)}>
        {#each options.file_patterns as [pattern, example] (pattern)}<option value={pattern}>{example}</option>{/each}
        <option value="">{say("manager.keyPattern.own")}</option>
      </select>
    </label>
    <label class="line">{say("manager.fileRule.pattern")}
      <input class="code" bind:value={rule.name} spellcheck="false" />
    </label>
    <p class="hint">{say("manager.fileRule.patternHint", { parts: options.file_parts.map((part) => `[${part}]`).join(" ") })}</p>
    <label class="line">{say("manager.fileRule.subfolder")}
      <input class="code" bind:value={rule.subfolder} spellcheck="false" />
    </label>
    <p class="hint">{say("manager.fileRule.subfolderHint")}</p>
    <label class="line">{say("manager.fileRule.how")}
      <select value={rule.moves ? "move" : "copy"} onchange={(event) => (rule.moves = event.currentTarget.value === "move")}>
        <option value="copy">{say("manager.fileRule.copy")}</option>
        <option value="move">{say("manager.fileRule.move")}</option>
      </select>
    </label>
    <p class="hint">{say("manager.fileRule.howHint")}</p>
  {/if}
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .check {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  .line {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .row {
    display: flex;
    gap: var(--space-3);
  }
  .row input {
    flex: 1;
  }
  .code {
    font-family: var(--mono);
  }
</style>
