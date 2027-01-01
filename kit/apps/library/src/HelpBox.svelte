<!-- The keys of a window of decker Library, and what to do when something is wrong (F1). -->
<script lang="ts">
  import { onMac, shownShortcut } from "$ui/commands/shortcut";
  import DiagnosisRow from "$ui/parts/diagnosis/DiagnosisRow.svelte";
  import { dialog } from "$ui/parts/dialog";
  import type { LibraryKind } from "$ui/wire/LibraryKind";
  import { say } from "$ui/words/words";
  import { keysOf } from "./keys";

  interface Props {
    kind: LibraryKind;
    onclose: () => void;
  }
  let { kind, onclose }: Props = $props();

  const mac = onMac();
  // svelte-ignore state_referenced_locally
  const shown = keysOf(kind);
</script>

<div class="veil" role="presentation" onclick={(event) => event.target === event.currentTarget && onclose()}>
  <div class="dialog box" role="dialog" tabindex="-1" aria-label={say("manager.keys")} use:dialog={onclose}>
    <h2>{say("manager.keys")}</h2>
    <dl>
      {#each shown as [name, keys] (name)}
        <dt>{say(`manager.key.${name}`)}</dt>
        <dd><kbd>{shownShortcut(keys, mac)}</kbd></dd>
      {/each}
    </dl>
    <DiagnosisRow />
    <div class="actions"><button type="button" class="main" data-first onclick={onclose}>{say("manager.close")}</button></div>
  </div>
</div>

<style>
  .box {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    width: 440px;
    max-width: 100%;
    max-height: 100%;
    overflow-y: auto;
    padding: 20px;
    outline: none;
  }
  dl {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: var(--space-3) var(--space-6);
    margin: 0;
  }
  dd {
    margin: 0;
    text-align: right;
  }
</style>
