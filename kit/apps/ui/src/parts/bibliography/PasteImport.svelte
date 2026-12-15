<!--
  Adding works from outside: BibTeX pasted into a box, or a `.bib` or CSL-JSON file chosen
  on the disk. What was added, and what was already there, is said by the panel.
-->
<script lang="ts">
  import { say } from "../../words/words";

  interface Props {
    /** Called with the text to import. */
    onimport: (text: string) => void;
    oncancel: () => void;
  }
  let { onimport, oncancel }: Props = $props();

  let pasted = $state("");
</script>

<form
  class="paste"
  onsubmit={(event) => {
    event.preventDefault();
    if (pasted.trim() !== "") onimport(pasted);
  }}
>
  <textarea
    bind:value={pasted}
    rows="8"
    spellcheck="false"
    aria-label={say("bibliography.pasteField")}
    placeholder={say("bibliography.pasteField")}
  ></textarea>
  <div class="row">
    <button type="submit" disabled={pasted.trim() === ""}>{say("bibliography.pasteAdd")}</button>
    <button type="button" onclick={oncancel}>{say("bibliography.cancel")}</button>
  </div>
</form>

<style>
  .paste {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  textarea {
    padding: 4px 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--paper);
    color: var(--paper-ink);
    font-family: ui-monospace, monospace;
    font-size: 12px;
  }
  .row {
    display: flex;
    gap: 6px;
  }
</style>
