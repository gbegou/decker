<!-- What is added to the bibliography from a text pasted, or from files chosen. -->
<script lang="ts">
  import PasteImport from "$ui/parts/bibliography/PasteImport.svelte";
  import { say } from "$ui/words/words";

  interface Props {
    /** Asks for files, and takes them. */
    onfiles: () => void;
    onimport: (text: string) => void;
    oncancel: () => void;
  }
  let { onfiles, onimport, oncancel }: Props = $props();

  let paste: PasteImport | undefined = $state();
  /** Whether a text was pasted that is not imported yet. */
  export function changed(): boolean {
    return paste?.changed() ?? false;
  }
</script>

<h2>{say("manager.importTitle")}</h2>
<div class="files">
  <button type="button" class="main" onclick={onfiles}>{say("manager.importFiles")}</button>
  <span class="hint">{say("manager.importFilesHint")}</span>
</div>
<PasteImport bind:this={paste} {onimport} {oncancel} />

<style>
  h2 {
    margin-bottom: var(--space-5);
    font-size: 17px;
  }
  .files {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    margin-bottom: var(--space-6);
  }
  .files button {
    flex: none;
  }
</style>
