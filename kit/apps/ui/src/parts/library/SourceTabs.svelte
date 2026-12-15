<!--
  The switch between a document's own list and the person's master file, shared by the
  bibliography and the notation panels: two buttons, "This document" and "Library".
-->
<script lang="ts">
  import { say } from "../../words/words";

  interface Props {
    source: "document" | "library";
    /** Called with the source the person chose. */
    onselect: (source: "document" | "library") => void;
  }
  let { source, onselect }: Props = $props();
</script>

<button type="button" aria-pressed={source === "document"} onclick={() => onselect("document")}>{say("bibliography.source.document")}</button>
<button type="button" aria-pressed={source === "library"} onclick={() => onselect("library")}>{say("bibliography.source.library")}</button>

<style>
  button[aria-pressed="true"] {
    background: var(--line);
  }
</style>
