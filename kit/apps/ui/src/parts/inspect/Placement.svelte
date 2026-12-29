<!--
  Where a figure or a table goes: at the top or the foot of a page, on a page of its own turned sideways, or
  across the columns of a page in two columns.
-->
<script lang="ts">
  import type { BlockAttrs } from "../../wire/BlockAttrs";
  import { say } from "../../words/words";

  /** Where it may stand, in the order of the menu. */
  const PLACES = ["here", "top", "bottom", "nearest", "page"] as const;

  interface Props {
    attrs: BlockAttrs;
    /** Called with a change to make to a copy of the attributes. */
    onchange: (change: (attrs: BlockAttrs) => void) => void;
  }
  let { attrs, onchange }: Props = $props();
</script>

<label>
  <span>{say("block.place")}</span>
  <select
    value={attrs.place ?? ""}
    onchange={(event) => {
      const place = PLACES.find((one) => one === event.currentTarget.value) ?? null;
      onchange((copy) => (copy.place = place));
    }}
  >
    <option value="">{say("block.place.layout")}</option>
    {#each PLACES as place}
      <option value={place}>{say(`block.place.${place}`)}</option>
    {/each}
  </select>
</label>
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
