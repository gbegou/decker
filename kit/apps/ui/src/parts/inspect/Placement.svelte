<!--
  Where a figure or a table goes: its label, on a page of its own turned sideways, or
  across the columns of a page in two columns.
-->
<script lang="ts">
  import type { BlockAttrs } from "../../wire/BlockAttrs";
  import type { Words } from "../../words/en";
  import { say } from "../../words/words";

  interface Props {
    attrs: BlockAttrs;
    /** The hint of the label field: `fig:setup`, `tab:speeds`. */
    hint: keyof Words;
    /** Called with a change to make to a copy of the attributes. */
    onchange: (change: (attrs: BlockAttrs) => void) => void;
  }
  let { attrs, hint, onchange }: Props = $props();
</script>

<label class="check">
  <input
    type="checkbox"
    checked={attrs.landscape}
    onchange={(event) => {
      const on = event.currentTarget.checked;
      onchange((copy) => (copy.landscape = on));
    }}
  />
  <span>{say("block.landscape")}</span>
</label>
<label class="check">
  <input
    type="checkbox"
    checked={attrs.wide}
    onchange={(event) => {
      const on = event.currentTarget.checked;
      onchange((copy) => (copy.wide = on));
    }}
  />
  <span>{say("block.wide")}</span>
</label>
<label>
  <span>{say("block.label")}</span>
  <input
    value={attrs.label ?? ""}
    placeholder={say(hint)}
    spellcheck="false"
    onchange={(event) => {
      const label = event.currentTarget.value.trim() || null;
      onchange((copy) => (copy.label = label));
    }}
  />
</label>
