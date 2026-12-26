<!--
  How much what is behind is seen through something, in percent: 0 when it is all there. `seen` is the
  other share, the one files have.
-->
<script lang="ts">
  import { decimalOf } from "../../document/fields";
  import { say } from "../../words/words";

  interface Props {
    /** How much of it is seen, in percent. */
    seen: number;
    onchange: (seen: number) => void;
  }
  let { seen, onchange }: Props = $props();
</script>

<input
  type="number"
  step="any"
  min="0"
  max="100"
  data-field="transparency"
  aria-label={say("fields.transparency")}
  data-tip={say("fields.transparency")}
  value={Math.round(100 - seen)}
  onchange={(event) => {
    const clear = decimalOf(event.currentTarget.value, { min: 0, max: 100 });
    if (typeof clear === "number") onchange(100 - clear);
  }}
/>

<style>
  input {
    width: 56px;
  }
</style>
