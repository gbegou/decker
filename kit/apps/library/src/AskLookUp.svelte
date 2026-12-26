<!-- The first time something is to be looked up at doi.org: what is sent and to whom, and whether it may be. -->
<script lang="ts">
  import { libraryOptions } from "$ui/library/open.svelte";
  import { say } from "$ui/words/words";
  import type { LibraryBackend } from "./backend";
  import type { Tools } from "./tools";

  interface Props {
    backend: LibraryBackend;
    tools: Tools;
    onallowed: () => void;
    oncancel: () => void;
  }
  let { backend, tools, onallowed, oncancel }: Props = $props();

  async function allow(): Promise<void> {
    tools.chose(await libraryOptions(backend, { type: "AllowLookUp", value: { allowed: true } }));
    onallowed();
  }
</script>

<div class="ask" role="alert">
  <h3>{say("manager.askAllow")}</h3>
  <p>{say("manager.askAllowMore")}</p>
  <div class="actions start">
    <button type="button" class="main" onclick={() => void allow()}>{say("manager.allow")}</button>
    <button type="button" onclick={oncancel}>{say("manager.cancel")}</button>
  </div>
</div>

<style>
  .ask {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-5);
    border-radius: var(--radius);
    background: var(--warning-soft);
  }
</style>
