<!--
  The switches of an equation on its own line: whether it takes a number, whether it goes with the
  equation right above it, and whether those that go with it share its number (3a, 3b).
-->
<script lang="ts">
  import type { Block } from "../../wire/Block";
  import type { Equation } from "../../wire/Equation";
  import { say } from "../../words/words";

  interface Props {
    equation: Equation;
    /** Changes the block: `change` gets a copy to modify. */
    onchange: (change: (copy: Block) => void) => void;
  }
  let { equation, onchange }: Props = $props();

  /** Changes one of the switches. */
  function set(field: "numbered" | "aligned" | "lettered", on: boolean): void {
    onchange((copy) => {
      if (copy.kind.type === "Equation") copy.kind.value[field] = on;
    });
  }
</script>

<label class="check">
  <input type="checkbox" checked={equation.numbered} onchange={(event) => set("numbered", event.currentTarget.checked)} />
  <span>{say("equation.numbered")}</span>
</label>
<label class="check">
  <input type="checkbox" data-field="aligned" checked={equation.aligned} data-tip={say("equation.aligned.help")} onchange={(event) => set("aligned", event.currentTarget.checked)} />
  <span>{say("equation.aligned")}</span>
</label>
<!-- The first of a row has the letters; one that goes with another follows it. -->
{#if !equation.aligned || equation.lettered}
  <label class="check">
    <input type="checkbox" data-field="lettered" checked={equation.lettered} data-tip={say("equation.lettered.help")} onchange={(event) => set("lettered", event.currentTarget.checked)} />
    <span>{say("equation.lettered")}</span>
  </label>
{/if}
