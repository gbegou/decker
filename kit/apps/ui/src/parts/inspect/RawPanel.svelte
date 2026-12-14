<!--
  The panel of a block of raw Typst: the Typst markup printed as it is, and what the
  LaTeX export writes in its place.
-->
<script lang="ts">
  import type { Raw } from "../../wire/Raw";
  import { say } from "../../words/words";

  interface Props {
    raw: Raw;
    /** Called with the block as changed in a field. */
    onchange: (raw: Raw) => void;
  }
  let { raw, onchange }: Props = $props();

  let field: HTMLTextAreaElement | undefined = $state();

  /** Gives the keyboard to the field of the Typst markup. */
  export function focus(): void {
    field?.focus();
  }
</script>

<h2>{say("inspector.raw")}</h2>
<label>
  <span>{say("raw.typst")}</span>
  <textarea
    bind:this={field}
    class="code"
    rows="8"
    spellcheck="false"
    value={raw.typst}
    onchange={(event) => onchange({ ...raw, typst: event.currentTarget.value })}
  ></textarea>
</label>
<label>
  <span>{say("raw.latex")}</span>
  <textarea
    class="code"
    rows="4"
    spellcheck="false"
    value={raw.latex}
    onchange={(event) => onchange({ ...raw, latex: event.currentTarget.value })}
  ></textarea>
</label>
